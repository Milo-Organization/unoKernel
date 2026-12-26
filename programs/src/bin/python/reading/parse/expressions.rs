//! Expressions, from the ones that hold together the least to single values.

use super::{Parser, Result};
use crate::reading::tokens::{Kind, Problem};
use crate::reading::tree::{
    Argument, Binary, Collects, Compare, Comprehension, ComprehensionLoop, Constant, Expression,
    ExpressionKind, Function, Name, Parameter, Parameters, Piece, Statement, StatementKind, Unary,
};
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

fn expression(line: u32, kind: ExpressionKind) -> Expression {
    Expression { line, kind }
}

/// How strongly a sign between two values holds them together, and what it means.
fn binary(kind: &Kind) -> Option<(u32, Binary)> {
    let Kind::Sign(sign) = kind else { return None };
    Some(match *sign {
        "|" => (1, Binary::Or),
        "^" => (2, Binary::Xor),
        "&" => (3, Binary::And),
        "<<" => (4, Binary::ShiftLeft),
        ">>" => (4, Binary::ShiftRight),
        "+" => (5, Binary::Add),
        "-" => (5, Binary::Subtract),
        "*" => (6, Binary::Multiply),
        "/" => (6, Binary::Divide),
        "//" => (6, Binary::FloorDivide),
        "%" => (6, Binary::Modulo),
        "@" => (6, Binary::MatrixMultiply),
        _ => return None,
    })
}

impl Parser<'_> {
    /// Whether an expression can begin here.
    fn can_begin(&self) -> bool {
        match self.kind() {
            Kind::Name(_)
            | Kind::Int(..)
            | Kind::Float(_)
            | Kind::Imaginary(_)
            | Kind::Text(_)
            | Kind::Bytes(_)
            | Kind::Joined(..) => true,
            Kind::Keyword(word) => {
                matches!(
                    *word,
                    "None" | "True" | "False" | "not" | "lambda" | "yield"
                )
            }
            Kind::Sign(sign) => matches!(*sign, "(" | "[" | "{" | "-" | "+" | "~" | "..." | "*"),
            _ => false,
        }
    }

    /// Several with commas between them make a tuple.
    fn tuple_of(&mut self, one: fn(&mut Self) -> Result<Expression>) -> Result<Expression> {
        let line = self.line();
        let first = one(self)?;
        if !self.is_sign(",") {
            return Ok(first);
        }
        let mut all = vec![first];
        while self.take_sign(",") {
            if !self.can_begin() {
                break;
            }
            all.push(one(self)?);
        }
        Ok(expression(line, ExpressionKind::Tuple(all)))
    }

    pub(super) fn expressions(&mut self) -> Result<Expression> {
        self.tuple_of(Self::star_or_expression)
    }

    /// Also `yield`, for the right side of assignments and statements.
    pub(super) fn star_expressions(&mut self) -> Result<Expression> {
        if self.is_word("yield") {
            return self.yield_expression();
        }
        self.tuple_of(Self::star_or_named)
    }

    fn star_or_expression(&mut self) -> Result<Expression> {
        self.star_or(Self::expression)
    }

    fn star_or_named(&mut self) -> Result<Expression> {
        self.star_or(Self::named_expression)
    }

    fn star_or(&mut self, other: fn(&mut Self) -> Result<Expression>) -> Result<Expression> {
        let line = self.line();
        if self.take_sign("*") {
            let value = self.binary_expression(1)?;
            return Ok(expression(line, ExpressionKind::Star(Box::new(value))));
        }
        other(self)
    }

    /// Something that a loop or `with` assigns to, so `in` is not a part of it.
    pub(super) fn star_target(&mut self) -> Result<Expression> {
        self.star_or(|parser| parser.binary_expression(1))
    }

    pub(super) fn target_list(&mut self) -> Result<Expression> {
        let target = self.tuple_of(Self::star_target)?;
        super::check_target(&target)?;
        Ok(target)
    }

    fn yield_expression(&mut self) -> Result<Expression> {
        let line = self.line();
        self.skip();
        if self.take_word("from") {
            let value = self.expression()?;
            return Ok(expression(line, ExpressionKind::YieldFrom(Box::new(value))));
        }
        let value = if self.can_begin() {
            Some(Box::new(self.star_expressions()?))
        } else {
            None
        };
        Ok(expression(line, ExpressionKind::Yield(value)))
    }

    /// An expression, or `name := value`.
    pub(super) fn named_expression(&mut self) -> Result<Expression> {
        let line = self.line();
        if let Kind::Name(name) = self.kind()
            && matches!(self.tokens[self.at + 1].kind, Kind::Sign(":="))
        {
            let name = name.clone();
            self.skip();
            self.skip();
            let value = self.expression()?;
            return Ok(expression(
                line,
                ExpressionKind::Named(name, Box::new(value)),
            ));
        }
        self.expression()
    }

    pub(super) fn expression(&mut self) -> Result<Expression> {
        self.deeper(Self::choice)
    }

    fn choice(&mut self) -> Result<Expression> {
        let line = self.line();
        if self.is_word("lambda") {
            return self.lambda();
        }
        let value = self.or_expression()?;
        if !self.take_word("if") {
            return Ok(value);
        }
        let condition = self.or_expression()?;
        if !self.take_word("else") {
            return Err(self.problem("expected 'else' after 'if' expression"));
        }
        let otherwise = self.expression()?;
        let parts = Box::new([condition, value, otherwise]);
        Ok(expression(line, ExpressionKind::Choice(parts)))
    }

    fn lambda(&mut self) -> Result<Expression> {
        let line = self.line();
        self.skip();
        let scope = self.new_scope();
        let parameters = self.parameters(":", false)?;
        self.need_sign(":")?;
        let value = self.expression()?;
        let body = vec![Statement {
            line,
            kind: StatementKind::Return(Some(value)),
        }];
        let function = Function {
            scope,
            name: "<lambda>".into(),
            parameters,
            body,
            decorators: Vec::new(),
        };
        Ok(expression(line, ExpressionKind::Lambda(Box::new(function))))
    }

    /// The parameters of a function, until `end`.
    pub(super) fn parameters(&mut self, end: &str, with_types: bool) -> Result<Parameters> {
        let mut result = Parameters::default();
        let mut was_star = false;
        while !self.is_sign(end) {
            if self.take_sign("/") {
                if was_star || result.positional.is_empty() || result.positional_only > 0 {
                    return Err(self.invalid());
                }
                result.positional_only = result.positional.len();
            } else if self.take_sign("**") {
                result.double_star = Some(self.parameter_name(with_types)?);
                self.take_sign(",");
                break;
            } else if self.take_sign("*") {
                if was_star {
                    return Err(self.problem("* argument may appear only once"));
                }
                was_star = true;
                if !self.is_sign(",") {
                    result.star = Some(self.parameter_name(with_types)?);
                } else if matches!(self.tokens[self.at + 1].kind, Kind::Sign(sign) if sign == end) {
                    return Err(self.problem("named parameters must follow bare *"));
                }
            } else {
                let name = self.parameter_name(with_types)?;
                let default = if self.take_sign("=") {
                    Some(self.expression()?)
                } else {
                    None
                };
                if was_star {
                    result.named_only.push(Parameter { name, default });
                } else {
                    let last = result.positional.last();
                    if default.is_none() && last.is_some_and(|last| last.default.is_some()) {
                        let message =
                            "parameter without a default follows parameter with a default";
                        return Err(self.problem(message));
                    }
                    result.positional.push(Parameter { name, default });
                }
            }
            if !self.take_sign(",") {
                break;
            }
        }
        let positional = result.positional.iter().map(|one| &one.name);
        let named = result.named_only.iter().map(|one| &one.name);
        let others = result.star.iter().chain(&result.double_star);
        let names: Vec<&Name> = positional.chain(named).chain(others).collect();
        for (place, name) in names.iter().enumerate() {
            if names[..place].contains(name) {
                let message = alloc::format!("duplicate parameter '{name}' in function definition");
                return Err(self.problem(message));
            }
        }
        Ok(result)
    }

    /// Remembers the text since `start` as an annotation.
    pub(super) fn annotate(&mut self, name: Name, start: usize) {
        let end = self.tokens[self.at - 1].end;
        let text = self.text.get(start..end).unwrap_or("");
        self.annotations.push((name, text.into()));
    }

    fn parameter_name(&mut self, with_types: bool) -> Result<Name> {
        let name = self.name()?;
        if with_types && self.take_sign(":") {
            let start = self.tokens[self.at].start;
            self.star_or_expression()?;
            self.annotate(name.clone(), start);
        }
        Ok(name)
    }

    fn or_expression(&mut self) -> Result<Expression> {
        self.logic("or", false, |parser| {
            parser.logic("and", true, Self::not_expression)
        })
    }

    fn logic(
        &mut self,
        word: &str,
        is_and: bool,
        part: fn(&mut Self) -> Result<Expression>,
    ) -> Result<Expression> {
        let line = self.line();
        let first = part(self)?;
        if !self.is_word(word) {
            return Ok(first);
        }
        let mut all = vec![first];
        while self.take_word(word) {
            all.push(part(self)?);
        }
        Ok(expression(line, ExpressionKind::Logic(is_and, all)))
    }

    fn not_expression(&mut self) -> Result<Expression> {
        let line = self.line();
        if self.take_word("not") {
            let value = self.deeper(Self::not_expression)?;
            let kind = ExpressionKind::Unary(Unary::Not, Box::new(value));
            return Ok(expression(line, kind));
        }
        self.comparison()
    }

    fn comparison(&mut self) -> Result<Expression> {
        let line = self.line();
        let first = self.binary_expression(1)?;
        let mut others = Vec::new();
        loop {
            let compare = match self.kind() {
                Kind::Sign("==") => Compare::Equal,
                Kind::Sign("!=") => Compare::NotEqual,
                Kind::Sign("<") => Compare::Less,
                Kind::Sign("<=") => Compare::LessEqual,
                Kind::Sign(">") => Compare::Greater,
                Kind::Sign(">=") => Compare::GreaterEqual,
                Kind::Keyword("in") => Compare::In,
                Kind::Keyword("is") => {
                    self.skip();
                    let compare = if self.take_word("not") {
                        Compare::IsNot
                    } else {
                        Compare::Is
                    };
                    others.push((compare, self.binary_expression(1)?));
                    continue;
                }
                Kind::Keyword("not")
                    if matches!(self.tokens[self.at + 1].kind, Kind::Keyword("in")) =>
                {
                    self.skip();
                    Compare::NotIn
                }
                _ => break,
            };
            self.skip();
            others.push((compare, self.binary_expression(1)?));
        }
        if others.is_empty() {
            return Ok(first);
        }
        let kind = ExpressionKind::Compare(Box::new(first), others);
        Ok(expression(line, kind))
    }

    /// Everything with a sign that holds at least as strongly as `least`.
    pub(super) fn binary_expression(&mut self, least: u32) -> Result<Expression> {
        let line = self.line();
        let mut left = self.unary_expression()?;
        while let Some((strength, operation)) = binary(self.kind()) {
            if strength < least {
                break;
            }
            self.skip();
            let right = self.binary_expression(strength + 1)?;
            let kind = ExpressionKind::Binary(operation, Box::new(left), Box::new(right));
            left = expression(line, kind);
        }
        Ok(left)
    }

    fn unary_expression(&mut self) -> Result<Expression> {
        let line = self.line();
        let operation = match self.kind() {
            Kind::Sign("-") => Unary::Minus,
            Kind::Sign("+") => Unary::Plus,
            Kind::Sign("~") => Unary::Invert,
            _ => return self.power(),
        };
        self.skip();
        let value = self.deeper(Self::unary_expression)?;
        let kind = ExpressionKind::Unary(operation, Box::new(value));
        Ok(expression(line, kind))
    }

    fn power(&mut self) -> Result<Expression> {
        let line = self.line();
        let base = self.primary()?;
        if !self.take_sign("**") {
            return Ok(base);
        }
        let power = self.deeper(Self::unary_expression)?;
        let kind = ExpressionKind::Binary(Binary::Power, Box::new(base), Box::new(power));
        Ok(expression(line, kind))
    }

    /// A value, and calls, items and attributes after it.
    fn primary(&mut self) -> Result<Expression> {
        let mut value = self.single()?;
        loop {
            let line = self.line();
            let kind = if self.take_sign(".") {
                ExpressionKind::Attribute(Box::new(value), self.name()?)
            } else if self.take_sign("(") {
                ExpressionKind::Call(Box::new(value), self.arguments()?)
            } else if self.take_sign("[") {
                let item = self.deeper(Self::item)?;
                self.need_sign("]")?;
                ExpressionKind::Item(Box::new(value), Box::new(item))
            } else {
                return Ok(value);
            };
            value = expression(line, kind);
        }
    }

    fn item(&mut self) -> Result<Expression> {
        self.tuple_of(Self::slice)
    }

    fn slice(&mut self) -> Result<Expression> {
        let line = self.line();
        let mut parts = [None, None, None];
        if !self.is_sign(":") {
            let value = self.star_or_named()?;
            if !self.is_sign(":") {
                return Ok(value);
            }
            parts[0] = Some(value);
        }
        for part in &mut parts[1..] {
            if !self.take_sign(":") {
                break;
            }
            if !matches!(self.kind(), Kind::Sign(":" | "]" | ",")) {
                *part = Some(self.expression()?);
            }
        }
        Ok(expression(line, ExpressionKind::Slice(Box::new(parts))))
    }

    /// The arguments of a call. The bracket is open already, and gets closed.
    pub(super) fn arguments(&mut self) -> Result<Vec<Argument>> {
        let mut arguments = Vec::new();
        let mut was_named = false;
        let mut has_dict = false;
        while !self.take_sign(")") {
            if self.take_sign("**") {
                arguments.push(Argument::DoubleStar(self.expression()?));
                has_dict = true;
                was_named = true;
            } else if self.take_sign("*") {
                if has_dict {
                    let message = "iterable argument unpacking follows keyword argument unpacking";
                    return Err(self.problem(message));
                }
                arguments.push(Argument::Star(self.expression()?));
            } else if let Kind::Name(name) = self.kind()
                && matches!(self.tokens[self.at + 1].kind, Kind::Sign("="))
            {
                let name = name.clone();
                self.skip();
                self.skip();
                arguments.push(Argument::Named(name, self.expression()?));
                was_named = true;
            } else {
                let mut value = self.named_expression()?;
                if self.is_word("for") {
                    value = self.comprehension(Collects::Generator, value, None)?;
                }
                if was_named {
                    let message = "positional argument follows keyword argument";
                    return Err(self.problem(message));
                }
                arguments.push(Argument::One(value));
            }
            if !self.take_sign(",") {
                self.need_sign(")")?;
                break;
            }
        }
        Ok(arguments)
    }

    fn comprehension(
        &mut self,
        collects: Collects,
        item: Expression,
        value: Option<Expression>,
    ) -> Result<Expression> {
        let line = item.line;
        let scope = self.new_scope();
        let mut loops = Vec::new();
        while self.take_word("for") {
            let target = self.target_list()?;
            if !self.take_word("in") {
                return Err(self.invalid());
            }
            let iterable = self.or_expression()?;
            let mut conditions = Vec::new();
            while self.take_word("if") {
                conditions.push(self.or_expression()?);
            }
            loops.push(ComprehensionLoop {
                target,
                iterable,
                conditions,
            });
        }
        if self.is_word("async") {
            return Err(self.problem("async is not supported"));
        }
        let comprehension = Comprehension {
            scope,
            collects,
            item,
            value,
            loops,
        };
        let kind = ExpressionKind::Comprehension(Box::new(comprehension));
        Ok(expression(line, kind))
    }

    fn single(&mut self) -> Result<Expression> {
        let line = self.line();
        let kind = match self.kind().clone() {
            Kind::Name(name) => ExpressionKind::Name(name),
            Kind::Int(digits, base) => ExpressionKind::Constant(Constant::Int(digits, base)),
            Kind::Float(number) => ExpressionKind::Constant(Constant::Float(number)),
            Kind::Imaginary(number) => {
                let parts = [0.0, number].map(|part| {
                    let part = ExpressionKind::Constant(Constant::Float(part));
                    Argument::One(expression(line, part))
                });
                let class = expression(line, ExpressionKind::Name("complex".into()));
                ExpressionKind::Call(Box::new(class), parts.into())
            }
            Kind::Text(_) | Kind::Joined(..) => return self.texts(),
            Kind::Bytes(first) => {
                self.skip();
                let mut all = first.to_vec();
                while let Kind::Bytes(more) = self.kind() {
                    all.extend_from_slice(more);
                    self.skip();
                }
                let kind = ExpressionKind::Constant(Constant::Bytes(all.into()));
                return Ok(expression(line, kind));
            }
            Kind::Keyword("None") => ExpressionKind::Constant(Constant::None),
            Kind::Keyword("True") => ExpressionKind::Constant(Constant::True),
            Kind::Keyword("False") => ExpressionKind::Constant(Constant::False),
            Kind::Sign("...") => ExpressionKind::Constant(Constant::Dots),
            Kind::Sign("(") => return self.deeper(Self::brackets),
            Kind::Sign("[") => return self.deeper(Self::list),
            Kind::Sign("{") => return self.deeper(Self::braces),
            _ => return Err(self.invalid()),
        };
        self.skip();
        Ok(expression(line, kind))
    }

    fn brackets(&mut self) -> Result<Expression> {
        let line = self.line();
        self.skip();
        if self.take_sign(")") {
            return Ok(expression(line, ExpressionKind::Tuple(Vec::new())));
        }
        let mut value = self.star_expressions()?;
        if self.is_word("for") {
            value = self.comprehension(Collects::Generator, value, None)?;
        }
        self.need_sign(")")?;
        if matches!(value.kind, ExpressionKind::Star(_)) {
            let message = "cannot use starred expression here";
            return Err(Problem::new(line, message));
        }
        Ok(value)
    }

    fn list(&mut self) -> Result<Expression> {
        let line = self.line();
        self.skip();
        let mut all = Vec::new();
        while !self.take_sign("]") {
            let value = self.star_or_named()?;
            if self.is_word("for") && all.is_empty() {
                let result = self.comprehension(Collects::List, value, None)?;
                self.need_sign("]")?;
                return Ok(result);
            }
            all.push(value);
            if !self.take_sign(",") {
                self.need_sign("]")?;
                break;
            }
        }
        Ok(expression(line, ExpressionKind::List(all)))
    }

    /// A dictionary or a set.
    fn braces(&mut self) -> Result<Expression> {
        let line = self.line();
        self.skip();
        let mut items = Vec::new();
        let mut values = Vec::new();
        while !self.take_sign("}") {
            if self.take_sign("**") {
                items.push((None, self.binary_expression(1)?));
            } else {
                let key = self.star_or_named()?;
                if self.take_sign(":") {
                    let value = self.expression()?;
                    if self.is_word("for") && items.is_empty() {
                        let result = self.comprehension(Collects::Dict, key, Some(value))?;
                        self.need_sign("}")?;
                        return Ok(result);
                    }
                    items.push((Some(key), value));
                } else {
                    if self.is_word("for") && values.is_empty() {
                        let result = self.comprehension(Collects::Set, key, None)?;
                        self.need_sign("}")?;
                        return Ok(result);
                    }
                    values.push(key);
                }
            }
            if !items.is_empty() && !values.is_empty() {
                return Err(self.invalid());
            }
            if !self.take_sign(",") {
                self.need_sign("}")?;
                break;
            }
        }
        let kind = if values.is_empty() {
            ExpressionKind::Dict(items)
        } else {
            ExpressionKind::Set(values)
        };
        Ok(expression(line, kind))
    }

    /// Texts next to each other become one.
    fn texts(&mut self) -> Result<Expression> {
        let line = self.line();
        let mut pieces: Vec<Piece> = Vec::new();
        let mut is_joined = false;
        loop {
            match self.kind().clone() {
                Kind::Text(text) => pieces.push(Piece::Text(text)),
                Kind::Joined(text, is_raw) => {
                    is_joined = true;
                    pieces.extend(self.joined(&text, is_raw)?);
                }
                _ => break,
            }
            self.skip();
        }
        if is_joined {
            return Ok(expression(line, ExpressionKind::Joined(pieces)));
        }
        let text: Rc<str> = match &pieces[..] {
            [Piece::Text(only)] => only.clone(),
            _ => {
                let mut all = String::new();
                for piece in &pieces {
                    if let Piece::Text(text) = piece {
                        all.push_str(text);
                    }
                }
                all.into()
            }
        };
        let kind = ExpressionKind::Constant(Constant::Text(text));
        Ok(expression(line, kind))
    }
}

//! Makes statements out of tokens.

mod expressions;
mod patterns;
mod strings;

use super::tokens::{self, Kind, Problem, Token};
use super::tree::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

type Result<T> = core::result::Result<T, Problem>;

/// Deeper than this, and there would be no more room on the stack.
const DEEPEST: usize = 90;

pub struct Parser<'a> {
    text: &'a str,
    tokens: Vec<Token>,
    at: usize,
    /// The number of the next function, class or comprehension.
    scopes: usize,
    depth: usize,
    /// Those of the function whose parameters are being read.
    annotations: Vec<(Name, Rc<str>)>,
}

/// A whole file, or what someone has typed. Also returns how many scopes there are.
pub fn parse(text: &str) -> Result<(Block, usize)> {
    let mut parser = Parser::new(text, 1)?;
    let mut block = Vec::new();
    while parser.kind() != &Kind::End {
        parser.statement(&mut block)?;
    }
    Ok((block, parser.scopes))
}

/// Only one expression, for `eval`.
pub fn parse_expression(text: &str) -> Result<(Expression, usize)> {
    let mut parser = Parser::new(text.trim(), 1)?;
    let expression = parser.expressions()?;
    parser.take_newline();
    if parser.kind() != &Kind::End {
        return Err(parser.invalid());
    }
    Ok((expression, parser.scopes))
}

impl<'a> Parser<'a> {
    fn new(text: &'a str, scopes: usize) -> Result<Self> {
        Ok(Self {
            text,
            tokens: tokens::read(text)?,
            at: 0,
            scopes,
            depth: 0,
            annotations: Vec::new(),
        })
    }

    fn kind(&self) -> &Kind {
        &self.tokens[self.at].kind
    }

    fn line(&self) -> u32 {
        self.tokens[self.at].line
    }

    fn skip(&mut self) {
        // The last token is the end, which stays.
        self.at = (self.at + 1).min(self.tokens.len() - 1);
    }

    fn problem(&self, message: impl Into<String>) -> Problem {
        let mut problem = Problem::new(self.line(), message);
        problem.is_unfinished = self.kind() == &Kind::End;
        problem
    }

    fn invalid(&self) -> Problem {
        let mut problem = match self.kind() {
            Kind::Indent => self.problem("unexpected indent"),
            Kind::Dedent => self.problem("unexpected unindent"),
            _ => self.problem("invalid syntax"),
        };
        problem.is_indentation = matches!(self.kind(), Kind::Indent | Kind::Dedent);
        problem
    }

    fn is_sign(&self, sign: &str) -> bool {
        matches!(self.kind(), Kind::Sign(found) if *found == sign)
    }

    fn is_word(&self, word: &str) -> bool {
        matches!(self.kind(), Kind::Keyword(found) if *found == word)
    }

    /// Goes past this sign if it is the next token.
    fn take_sign(&mut self, sign: &str) -> bool {
        let is_it = self.is_sign(sign);
        if is_it {
            self.skip();
        }
        is_it
    }

    fn take_word(&mut self, word: &str) -> bool {
        let is_it = self.is_word(word);
        if is_it {
            self.skip();
        }
        is_it
    }

    fn take_newline(&mut self) -> bool {
        let is_it = self.kind() == &Kind::Newline;
        if is_it {
            self.skip();
        }
        is_it
    }

    fn need_sign(&mut self, sign: &str) -> Result<()> {
        if self.take_sign(sign) {
            return Ok(());
        }
        Err(match sign {
            ":" => self.problem("expected ':'"),
            _ => self.invalid(),
        })
    }

    fn name(&mut self) -> Result<Name> {
        let Kind::Name(name) = self.kind() else {
            return Err(self.invalid());
        };
        let name = name.clone();
        self.skip();
        Ok(name)
    }

    fn new_scope(&mut self) -> usize {
        self.scopes += 1;
        self.scopes - 1
    }

    fn deeper<T>(&mut self, action: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth >= DEEPEST {
            return Err(self.problem("too many nested parentheses"));
        }
        self.depth += 1;
        let result = action(self);
        self.depth -= 1;
        result
    }

    /// The statements after a colon: in the same line, or moved in below it.
    fn block(&mut self) -> Result<Block> {
        self.need_sign(":")?;
        let mut block = Vec::new();
        if !self.take_newline() {
            self.simple_statements(&mut block)?;
            return Ok(block);
        }
        if self.kind() != &Kind::Indent {
            let mut problem = self.problem("expected an indented block");
            problem.is_indentation = true;
            return Err(problem);
        }
        self.skip();
        while self.kind() != &Kind::Dedent {
            self.deeper(|parser| parser.statement(&mut block))?;
        }
        self.skip();
        Ok(block)
    }

    fn statement(&mut self, block: &mut Block) -> Result<()> {
        let line = self.line();
        let kind = match self.kind() {
            Kind::Keyword("if") => {
                self.skip();
                self.if_statement()?
            }
            Kind::Keyword("while") => {
                self.skip();
                let condition = self.named_expression()?;
                StatementKind::While(condition, self.block()?, self.otherwise()?)
            }
            Kind::Keyword("for") => {
                self.skip();
                let target = self.target_list()?;
                if !self.take_word("in") {
                    return Err(self.invalid());
                }
                let iterable = self.expressions()?;
                StatementKind::For(target, iterable, self.block()?, self.otherwise()?)
            }
            Kind::Keyword("try") => {
                self.skip();
                self.try_statement()?
            }
            Kind::Keyword("with") => {
                self.skip();
                self.with_statement()?
            }
            Kind::Keyword("def") => {
                self.skip();
                self.function(Vec::new())?
            }
            Kind::Keyword("class") => {
                self.skip();
                self.class(Vec::new())?
            }
            Kind::Keyword("async" | "await") => {
                return Err(self.problem("async is not supported"));
            }
            Kind::Sign("@") => self.decorated()?,
            Kind::Name(name) if &**name == "match" => match self.match_statement()? {
                Some(kind) => kind,
                None => return self.simple_statements(block),
            },
            Kind::Newline => {
                self.skip();
                return Ok(());
            }
            _ => return self.simple_statements(block),
        };
        block.push(Statement { line, kind });
        Ok(())
    }

    fn if_statement(&mut self) -> Result<StatementKind> {
        let condition = self.named_expression()?;
        let body = self.block()?;
        let line = self.line();
        let otherwise = if self.take_word("elif") {
            let kind = self.deeper(Self::if_statement)?;
            vec![Statement { line, kind }]
        } else {
            self.otherwise()?
        };
        Ok(StatementKind::If(condition, body, otherwise))
    }

    fn otherwise(&mut self) -> Result<Block> {
        if self.take_word("else") {
            self.block()
        } else {
            Ok(Vec::new())
        }
    }

    fn try_statement(&mut self) -> Result<StatementKind> {
        let body = self.block()?;
        let mut handlers = Vec::new();
        while self.is_word("except") {
            let line = self.line();
            self.skip();
            if self.is_sign("*") {
                return Err(self.problem("except* is not supported"));
            }
            let mut class = None;
            let mut name = None;
            if !self.is_sign(":") {
                class = Some(self.expressions()?);
                if self.take_word("as") {
                    name = Some(self.name()?);
                }
            }
            handlers.push(Handler {
                line,
                class,
                name,
                body: self.block()?,
            });
        }
        let otherwise = if handlers.is_empty() {
            Vec::new()
        } else {
            self.otherwise()?
        };
        let finally = if self.take_word("finally") {
            self.block()?
        } else {
            Vec::new()
        };
        if handlers.is_empty() && finally.is_empty() {
            return Err(self.problem("expected 'except' or 'finally' block"));
        }
        let last = handlers.len().saturating_sub(1);
        if handlers[..last]
            .iter()
            .any(|handler| handler.class.is_none())
        {
            return Err(self.problem("default 'except:' must be last"));
        }
        Ok(StatementKind::Try(Box::new(Try {
            body,
            handlers,
            otherwise,
            finally,
        })))
    }

    fn with_statement(&mut self) -> Result<StatementKind> {
        // With brackets around all of them, or without.
        let start = self.at;
        if self.take_sign("(") {
            let items = self.with_items(true);
            if let Ok(items) = items
                && self.take_sign(")")
                && self.is_sign(":")
            {
                return Ok(StatementKind::With(items, self.block()?));
            }
            self.at = start;
        }
        let items = self.with_items(false)?;
        Ok(StatementKind::With(items, self.block()?))
    }

    fn with_items(&mut self, in_brackets: bool) -> Result<Vec<(Expression, Option<Expression>)>> {
        let mut items = Vec::new();
        loop {
            let value = self.expression()?;
            let target = if self.take_word("as") {
                let target = self.star_target()?;
                check_target(&target)?;
                Some(target)
            } else {
                None
            };
            items.push((value, target));
            if !self.take_sign(",") || (in_brackets && self.is_sign(")")) {
                return Ok(items);
            }
        }
    }

    fn decorated(&mut self) -> Result<StatementKind> {
        let mut decorators = Vec::new();
        while self.take_sign("@") {
            decorators.push(self.named_expression()?);
            if !self.take_newline() {
                return Err(self.invalid());
            }
        }
        if self.take_word("def") {
            self.function(decorators)
        } else if self.take_word("class") {
            self.class(decorators)
        } else {
            Err(self.invalid())
        }
    }

    fn function(&mut self, decorators: Vec<Expression>) -> Result<StatementKind> {
        let scope = self.new_scope();
        let name = self.name()?;
        self.type_parameters()?;
        self.need_sign("(")?;
        self.annotations.clear();
        let mut parameters = self.parameters(")", true)?;
        self.need_sign(")")?;
        if self.take_sign("->") {
            let start = self.tokens[self.at].start;
            self.expression()?;
            self.annotate("return".into(), start);
        }
        parameters.annotations = core::mem::take(&mut self.annotations);
        Ok(StatementKind::Function(Box::new(Function {
            scope,
            name,
            parameters,
            body: self.block()?,
            decorators,
        })))
    }

    /// Something like `[T, U]` after a name, which changes nothing.
    fn type_parameters(&mut self) -> Result<bool> {
        let has_some = self.is_sign("[");
        if self.is_sign("[") {
            let mut depth = 0;
            loop {
                match self.kind() {
                    Kind::Sign("[") => depth += 1,
                    Kind::Sign("]") => depth -= 1,
                    Kind::End => return Err(self.invalid()),
                    _ => {}
                }
                self.skip();
                if depth == 0 {
                    break;
                }
            }
        }
        Ok(has_some)
    }

    fn class(&mut self, decorators: Vec<Expression>) -> Result<StatementKind> {
        let scope = self.new_scope();
        let name = self.name()?;
        let is_generic = self.type_parameters()?;
        let arguments = if self.take_sign("(") {
            self.arguments()?
        } else {
            Vec::new()
        };
        let line = self.line();
        let mut body = self.block()?;
        if is_generic {
            let name = |name: &str| Expression {
                line,
                kind: ExpressionKind::Name(name.into()),
            };
            let targets = vec![name("__class_getitem__")];
            body.push(Statement {
                line,
                kind: StatementKind::Assign(targets, name("__generic__")),
            });
        }
        Ok(StatementKind::Class(Box::new(Class {
            scope,
            name,
            arguments,
            body,
            decorators,
        })))
    }

    /// Statements in one line, with semicolons between them.
    fn simple_statements(&mut self, block: &mut Block) -> Result<()> {
        loop {
            let line = self.line();
            let kind = self.simple_statement()?;
            block.push(Statement { line, kind });
            if !self.take_sign(";") {
                break;
            }
            if self.kind() == &Kind::Newline {
                break;
            }
        }
        if self.take_newline() {
            return Ok(());
        }
        Err(self.invalid())
    }

    fn simple_statement(&mut self) -> Result<StatementKind> {
        let Kind::Keyword(word) = *self.kind() else {
            return self.expression_statement();
        };
        let ends = |parser: &Self| matches!(parser.kind(), Kind::Newline | Kind::Sign(";"));
        let kind = match word {
            "pass" => StatementKind::Pass,
            "break" => StatementKind::Break,
            "continue" => StatementKind::Continue,
            "return" => {
                self.skip();
                let value = if ends(self) {
                    None
                } else {
                    Some(self.star_expressions()?)
                };
                return Ok(StatementKind::Return(value));
            }
            "raise" => {
                self.skip();
                if ends(self) {
                    return Ok(StatementKind::Raise(None, None));
                }
                let error = self.expression()?;
                let cause = if self.take_word("from") {
                    Some(self.expression()?)
                } else {
                    None
                };
                return Ok(StatementKind::Raise(Some(error), cause));
            }
            "assert" => {
                self.skip();
                let condition = self.expression()?;
                let message = if self.take_sign(",") {
                    Some(self.expression()?)
                } else {
                    None
                };
                return Ok(StatementKind::Assert(condition, message));
            }
            "del" => {
                self.skip();
                let target = self.expressions()?;
                let targets = match target.kind {
                    ExpressionKind::Tuple(all) | ExpressionKind::List(all) => all,
                    _ => vec![target],
                };
                for target in &targets {
                    check_target(target)?;
                }
                return Ok(StatementKind::Delete(targets));
            }
            "global" | "nonlocal" => {
                self.skip();
                let mut names = vec![self.name()?];
                while self.take_sign(",") {
                    names.push(self.name()?);
                }
                return Ok(if word == "global" {
                    StatementKind::Global(names)
                } else {
                    StatementKind::Nonlocal(names)
                });
            }
            "import" => {
                self.skip();
                let mut modules = Vec::new();
                loop {
                    let module = self.dotted_name()?;
                    let name = self.other_name()?;
                    modules.push((module, name));
                    if !self.take_sign(",") {
                        return Ok(StatementKind::Import(modules));
                    }
                }
            }
            "from" => {
                self.skip();
                return self.import_from();
            }
            _ => return self.expression_statement(),
        };
        self.skip();
        Ok(kind)
    }

    fn expression_name(&mut self) -> Result<Expression> {
        let line = self.line();
        let kind = ExpressionKind::Name(self.name()?);
        Ok(Expression { line, kind })
    }

    fn dotted_name(&mut self) -> Result<Name> {
        let first = self.name()?;
        if !self.is_sign(".") {
            return Ok(first);
        }
        let mut name = String::from(&*first);
        while self.take_sign(".") {
            name.push('.');
            name.push_str(&self.name()?);
        }
        Ok(name.into())
    }

    fn other_name(&mut self) -> Result<Option<Name>> {
        if self.take_word("as") {
            return self.name().map(Some);
        }
        Ok(None)
    }

    fn import_from(&mut self) -> Result<StatementKind> {
        let mut up = 0;
        loop {
            if self.take_sign(".") {
                up += 1;
            } else if self.take_sign("...") {
                up += 3;
            } else {
                break;
            }
        }
        let module = if up > 0 && self.is_word("import") {
            "".into()
        } else {
            self.dotted_name()?
        };
        if !self.take_word("import") {
            return Err(self.invalid());
        }
        if self.take_sign("*") {
            return Ok(StatementKind::ImportFrom(up, module, None));
        }
        let in_brackets = self.take_sign("(");
        let mut names = Vec::new();
        loop {
            let name = self.name()?;
            names.push((name, self.other_name()?));
            if !self.take_sign(",") || (in_brackets && self.is_sign(")")) {
                break;
            }
        }
        if in_brackets {
            self.need_sign(")")?;
        }
        Ok(StatementKind::ImportFrom(up, module, Some(names)))
    }

    fn expression_statement(&mut self) -> Result<StatementKind> {
        // `type Name = something`
        if matches!(self.kind(), Kind::Name(name) if &**name == "type")
            && matches!(
                self.tokens.get(self.at + 1).map(|token| &token.kind),
                Some(Kind::Name(_))
            )
        {
            self.skip();
            let target = self.expression_name()?;
            self.type_parameters()?;
            self.need_sign("=")?;
            return Ok(StatementKind::Assign(vec![target], self.expression()?));
        }
        let first = self.star_expressions()?;
        if self.is_sign(":") {
            check_target(&first)?;
            self.skip();
            let start = self.tokens[self.at].start;
            self.expression()?;
            let end = self.tokens[self.at - 1].end;
            let annotation: Rc<str> = self.text.get(start..end).unwrap_or("").into();
            let value = if self.take_sign("=") {
                Some(self.star_expressions()?)
            } else {
                None
            };
            return Ok(StatementKind::Annotate(first, annotation, value));
        }
        if self.is_sign("=") {
            let mut targets = vec![first];
            while self.take_sign("=") {
                targets.push(self.star_expressions()?);
            }
            // At least two were pushed.
            let Some(value) = targets.pop() else {
                return Err(self.invalid());
            };
            for target in &targets {
                check_target(target)?;
            }
            return Ok(StatementKind::Assign(targets, value));
        }
        let operation = match self.kind() {
            Kind::Sign("+=") => Binary::Add,
            Kind::Sign("-=") => Binary::Subtract,
            Kind::Sign("*=") => Binary::Multiply,
            Kind::Sign("/=") => Binary::Divide,
            Kind::Sign("//=") => Binary::FloorDivide,
            Kind::Sign("%=") => Binary::Modulo,
            Kind::Sign("**=") => Binary::Power,
            Kind::Sign("@=") => Binary::MatrixMultiply,
            Kind::Sign("<<=") => Binary::ShiftLeft,
            Kind::Sign(">>=") => Binary::ShiftRight,
            Kind::Sign("&=") => Binary::And,
            Kind::Sign("|=") => Binary::Or,
            Kind::Sign("^=") => Binary::Xor,
            _ => return Ok(StatementKind::Expression(first)),
        };
        self.skip();
        match first.kind {
            ExpressionKind::Name(_) | ExpressionKind::Attribute(..) | ExpressionKind::Item(..) => {}
            _ => {
                let message = "this is an illegal expression for augmented assignment";
                return Err(Problem::new(first.line, message));
            }
        }
        let value = self.star_expressions()?;
        Ok(StatementKind::ChangeAssign(operation, first, value))
    }
}

/// Makes sure that something can be assigned to an expression.
fn check_target(target: &Expression) -> Result<()> {
    let what = match &target.kind {
        ExpressionKind::Name(_) | ExpressionKind::Attribute(..) | ExpressionKind::Item(..) => {
            return Ok(());
        }
        ExpressionKind::Tuple(all) | ExpressionKind::List(all) => {
            let is_star = |one: &&Expression| matches!(one.kind, ExpressionKind::Star(_));
            if all.iter().filter(is_star).count() > 1 {
                let message = "multiple starred expressions in assignment";
                return Err(Problem::new(target.line, message));
            }
            return all.iter().try_for_each(|one| match &one.kind {
                ExpressionKind::Star(inner) => check_target(inner),
                _ => check_target(one),
            });
        }
        ExpressionKind::Star(_) => {
            let message = "starred assignment target must be in a list or tuple";
            return Err(Problem::new(target.line, message));
        }
        ExpressionKind::Call(..) => "function call",
        ExpressionKind::Constant(Constant::None) => "None",
        ExpressionKind::Constant(Constant::True) => "True",
        ExpressionKind::Constant(Constant::False) => "False",
        ExpressionKind::Constant(_) => "literal",
        ExpressionKind::Compare(..) => "comparison",
        ExpressionKind::Lambda(_) => "lambda",
        _ => "expression",
    };
    Err(Problem::new(
        target.line,
        format!("cannot assign to {what} here"),
    ))
}

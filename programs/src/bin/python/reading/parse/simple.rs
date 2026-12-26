//! Statements that fit on one line.

use super::{Parser, Result};
use crate::reading::tokens::{Kind, Problem};
use crate::reading::tree::{
    Binary, Block, Constant, Expression, ExpressionKind, Name, Statement, StatementKind,
};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// Makes sure that something can be assigned to an expression.
pub(super) fn check_target(target: &Expression) -> Result<()> {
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

impl<'a> Parser<'a> {
    /// Statements in one line, with semicolons between them.
    pub(super) fn simple_statements(&mut self, block: &mut Block) -> Result<()> {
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

    pub(super) fn simple_statement(&mut self) -> Result<StatementKind> {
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

    pub(super) fn expression_name(&mut self) -> Result<Expression> {
        let line = self.line();
        let kind = ExpressionKind::Name(self.name()?);
        Ok(Expression { line, kind })
    }

    pub(super) fn dotted_name(&mut self) -> Result<Name> {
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

    pub(super) fn other_name(&mut self) -> Result<Option<Name>> {
        if self.take_word("as") {
            return self.name().map(Some);
        }
        Ok(None)
    }

    pub(super) fn import_from(&mut self) -> Result<StatementKind> {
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

    pub(super) fn expression_statement(&mut self) -> Result<StatementKind> {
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

//! Statements with others in them, such as `if` and `def`.

use super::{Parser, Result, check_target};
use crate::reading::tokens::Kind;
use crate::reading::tree::{
    Block, Class, Expression, ExpressionKind, Function, Handler, Statement, StatementKind, Try,
};
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

impl<'a> Parser<'a> {
    /// The statements after a colon: in the same line, or moved in below it.
    pub(super) fn block(&mut self) -> Result<Block> {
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

    pub(super) fn statement(&mut self, block: &mut Block) -> Result<()> {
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

    pub(super) fn if_statement(&mut self) -> Result<StatementKind> {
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

    pub(super) fn otherwise(&mut self) -> Result<Block> {
        if self.take_word("else") {
            self.block()
        } else {
            Ok(Vec::new())
        }
    }

    pub(super) fn try_statement(&mut self) -> Result<StatementKind> {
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

    pub(super) fn with_statement(&mut self) -> Result<StatementKind> {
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

    pub(super) fn with_items(
        &mut self,
        in_brackets: bool,
    ) -> Result<Vec<(Expression, Option<Expression>)>> {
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

    pub(super) fn decorated(&mut self) -> Result<StatementKind> {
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

    pub(super) fn function(&mut self, decorators: Vec<Expression>) -> Result<StatementKind> {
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
    pub(super) fn type_parameters(&mut self) -> Result<bool> {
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

    pub(super) fn class(&mut self, decorators: Vec<Expression>) -> Result<StatementKind> {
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
}

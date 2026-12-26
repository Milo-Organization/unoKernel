//! Steps for statements.

use super::blocks::Around;
use super::{Compiler, Mode, Result};
use crate::reading::code::Op;
use crate::reading::scopes::ScopeKind;
use crate::reading::tree::{
    Binary, Class, Expression, ExpressionKind, Name, Statement, StatementKind, Try, Unary,
};
use crate::values::value::Value;
use alloc::format;
use alloc::vec::Vec;

impl<'a> Compiler<'a> {
    pub(super) fn block(&mut self, block: &'a [Statement]) -> Result {
        for statement in block {
            self.line = statement.line;
            self.statement(statement)?;
        }
        Ok(())
    }

    fn scope_kind(&self) -> ScopeKind {
        self.scopes.0[self.unit.scope].kind
    }

    fn statement(&mut self, statement: &'a Statement) -> Result {
        match &statement.kind {
            StatementKind::Expression(value) => {
                if let ExpressionKind::Constant(_) = value.kind
                    && self.mode != Mode::Prompt
                {
                    return Ok(());
                }
                self.expression(value)?;
                let shows = self.mode == Mode::Prompt && self.scope_kind() == ScopeKind::Module;
                self.emit(if shows { Op::Echo } else { Op::Pop });
            }
            StatementKind::Assign(targets, value) => {
                self.expression(value)?;
                for (place, target) in targets.iter().enumerate() {
                    if place + 1 < targets.len() {
                        self.emit(Op::Copy);
                    }
                    self.assign(target)?;
                }
            }
            StatementKind::ChangeAssign(operation, target, value) => {
                self.change(*operation, target, value)?;
            }
            StatementKind::Annotate(target, annotation, value) => {
                if let Some(value) = value {
                    self.expression(value)?;
                    self.assign(target)?;
                }
                if self.scope_kind() == ScopeKind::Class
                    && let ExpressionKind::Name(name) = &target.kind
                {
                    self.text_constant(annotation);
                    let place = self.name_place("__annotations__");
                    self.emit(Op::LoadName(place));
                    self.text_constant(name);
                    self.emit(Op::SetItem);
                }
            }
            StatementKind::Delete(targets) => {
                for target in targets {
                    self.delete_target(target)?;
                }
            }
            StatementKind::Pass => {}
            StatementKind::Break => self.break_loop()?,
            StatementKind::Continue => self.continue_loop()?,
            StatementKind::Return(value) => {
                if self.scope_kind() != ScopeKind::Function {
                    return Err(self.problem("'return' outside function"));
                }
                match value {
                    Some(value) => self.expression(value)?,
                    None => self.none(),
                }
                self.return_value()?;
            }
            StatementKind::Raise(None, _) => {
                self.emit(Op::RaiseAgain);
            }
            StatementKind::Raise(Some(error), cause) => {
                self.expression(error)?;
                if let Some(cause) = cause {
                    self.expression(cause)?;
                    self.emit(Op::RaiseFrom);
                } else {
                    self.emit(Op::Raise);
                }
            }
            StatementKind::Assert(condition, message) => {
                self.expression(condition)?;
                let end = self.emit(Op::JumpIfTrue(0));
                match message {
                    Some(message) => self.expression(message)?,
                    None => self.none(),
                }
                self.emit(Op::AssertFailed);
                self.land(end);
            }
            StatementKind::Global(_) | StatementKind::Nonlocal(_) => {}
            StatementKind::Import(modules) => self.import(modules)?,
            StatementKind::ImportFrom(up, module, names) => {
                let dots = ".".repeat(*up as usize);
                let place = self.name_place(&format!("{dots}{module}"));
                self.emit(Op::ImportLast(place));
                let Some(names) = names else {
                    if self.scope_kind() != ScopeKind::Module {
                        return Err(self.problem("import * only allowed at module level"));
                    }
                    self.emit(Op::ImportAll);
                    return Ok(());
                };
                for (name, other) in names {
                    let place = self.name_place(name);
                    self.emit(Op::ImportFrom(place));
                    self.store(other.as_ref().unwrap_or(name));
                }
                self.emit(Op::Pop);
            }
            StatementKind::If(condition, body, otherwise) => {
                let jumps = self.jump_if_false(condition)?;
                self.block(body)?;
                if otherwise.is_empty() {
                    self.land_all(jumps);
                } else {
                    let end = self.emit(Op::Jump(0));
                    self.land_all(jumps);
                    self.block(otherwise)?;
                    self.land(end);
                }
            }
            StatementKind::While(condition, body, otherwise) => {
                let start = self.here();
                let jumps = self.jump_if_false(condition)?;
                let number = self.loop_body(start, false, body)?;
                self.land_all(jumps);
                self.block(otherwise)?;
                self.land_breaks(number);
            }
            StatementKind::For(target, iterable, body, otherwise) => {
                self.expression(iterable)?;
                self.emit(Op::GetIterator);
                let start = self.here();
                let end = self.emit(Op::ForNext(0));
                self.assign(target)?;
                let number = self.loop_body(start, true, body)?;
                self.land(end);
                self.block(otherwise)?;
                self.land_breaks(number);
            }
            StatementKind::Try(parts) => {
                self.finally(&parts.finally, |compiler| compiler.try_except(parts))?;
            }
            StatementKind::With(items, body) => self.with_items(items, body)?,
            StatementKind::Function(function) => {
                for decorator in &function.decorators {
                    self.expression(decorator)?;
                }
                self.function(function)?;
                for _ in &function.decorators {
                    self.emit(Op::Call(1));
                }
                self.store(&function.name);
            }
            StatementKind::Class(class) => self.class(class)?,
            StatementKind::Match(subject, cases) => self.match_cases(subject, cases)?,
        }
        Ok(())
    }

    fn import(&mut self, modules: &'a [(Name, Option<Name>)]) -> Result {
        for (module, name) in modules {
            let place = self.name_place(module);
            if let Some(name) = name {
                self.emit(Op::ImportLast(place));
                self.store(name);
            } else {
                self.emit(Op::Import(place));
                self.store(module.split('.').next().unwrap_or(module));
            }
        }
        Ok(())
    }

    /// Gives the value on the stack to a target.
    pub(super) fn assign(&mut self, target: &'a Expression) -> Result {
        match &target.kind {
            ExpressionKind::Name(name) => self.store(name),
            ExpressionKind::Attribute(value, name) => {
                self.expression(value)?;
                let place = self.name_place(name);
                self.emit(Op::StoreAttribute(place));
            }
            ExpressionKind::Item(value, key) => {
                self.expression(value)?;
                self.expression(key)?;
                self.emit(Op::SetItem);
            }
            ExpressionKind::Tuple(all) | ExpressionKind::List(all) => {
                let is_star = |one: &Expression| matches!(one.kind, ExpressionKind::Star(_));
                match all.iter().position(is_star) {
                    Some(place) => {
                        let after = all.len() - place - 1;
                        self.emit(Op::UnpackStar(place as u16, after as u16));
                    }
                    None => {
                        self.emit(Op::Unpack(all.len() as u32));
                    }
                }
                for one in all {
                    match &one.kind {
                        ExpressionKind::Star(inner) => self.assign(inner)?,
                        _ => self.assign(one)?,
                    }
                }
            }
            _ => return Err(self.problem("cannot assign to this expression")),
        }
        Ok(())
    }

    fn change(
        &mut self,
        operation: Binary,
        target: &'a Expression,
        value: &'a Expression,
    ) -> Result {
        match &target.kind {
            ExpressionKind::Name(name) => {
                self.load(name);
                self.expression(value)?;
                self.emit(Op::Change(operation));
                self.store(name);
            }
            ExpressionKind::Attribute(object, name) => {
                self.expression(object)?;
                self.emit(Op::Copy);
                let place = self.name_place(name);
                self.emit(Op::LoadAttribute(place));
                self.expression(value)?;
                self.emit(Op::Change(operation));
                self.emit(Op::Swap);
                self.emit(Op::StoreAttribute(place));
            }
            ExpressionKind::Item(object, key) => {
                self.expression(object)?;
                self.expression(key)?;
                self.emit(Op::CopyTwo);
                self.emit(Op::GetItem);
                self.expression(value)?;
                self.emit(Op::Change(operation));
                self.emit(Op::SinkTwo);
                self.emit(Op::SetItem);
            }
            _ => return Err(self.problem("cannot assign to this expression")),
        }
        Ok(())
    }

    fn delete_target(&mut self, target: &'a Expression) -> Result {
        match &target.kind {
            ExpressionKind::Name(name) => self.delete(name),
            ExpressionKind::Attribute(value, name) => {
                self.expression(value)?;
                let place = self.name_place(name);
                self.emit(Op::DeleteAttribute(place));
            }
            ExpressionKind::Item(value, key) => {
                self.expression(value)?;
                self.expression(key)?;
                self.emit(Op::DeleteItem);
            }
            ExpressionKind::Tuple(all) | ExpressionKind::List(all) => {
                for one in all {
                    self.delete_target(one)?;
                }
            }
            _ => return Err(self.problem("cannot delete this expression")),
        }
        Ok(())
    }

    fn try_except(&mut self, parts: &'a Try) -> Result {
        if parts.handlers.is_empty() {
            return self.block(&parts.body);
        }
        let handle = self.emit(Op::Handle(0));
        self.with_around(Around::Handled, |compiler| compiler.block(&parts.body))?;
        self.emit(Op::EndHandle);
        self.block(&parts.otherwise)?;
        let mut ends = Vec::new();
        ends.push(self.emit(Op::Jump(0)));

        self.land(handle);
        self.emit(Op::BeginError);
        let other = self.emit(Op::Handle(0));
        for handler in &parts.handlers {
            self.line = handler.line;
            let mut next = None;
            if let Some(class) = &handler.class {
                self.emit(Op::Copy);
                self.expression(class)?;
                self.emit(Op::IsError);
                next = Some(self.emit(Op::JumpIfFalse(0)));
            }
            match &handler.name {
                Some(name) => self.store(name),
                None => {
                    self.emit(Op::Pop);
                }
            }
            self.with_around(Around::Error, |compiler| compiler.block(&handler.body))?;
            if let Some(name) = &handler.name {
                // It would keep everything alive that the function had.
                self.none();
                self.store(name);
                self.delete(name);
            }
            self.emit(Op::EndHandle);
            self.emit(Op::EndError);
            ends.push(self.emit(Op::Jump(0)));
            if let Some(next) = next {
                self.land(next);
            }
        }
        // None of them wants it.
        self.emit(Op::EndHandle);
        self.emit(Op::EndError);
        self.emit(Op::PassOn);
        self.land(other);
        self.emit(Op::EndError);
        self.emit(Op::PassOn);
        self.land_all(ends);
        Ok(())
    }

    fn with_items(
        &mut self,
        items: &'a [(Expression, Option<Expression>)],
        body: &'a [Statement],
    ) -> Result {
        let Some(((value, target), rest)) = items.split_first() else {
            return self.block(body);
        };
        self.expression(value)?;
        self.with(
            |compiler| match target {
                Some(target) => compiler.assign(target),
                None => {
                    compiler.emit(Op::Pop);
                    Ok(())
                }
            },
            |compiler| compiler.with_items(rest, body),
        )
    }

    fn class(&mut self, class: &'a Class) -> Result {
        for decorator in &class.decorators {
            self.expression(decorator)?;
        }
        let outer = self.class.replace(class.name.clone());
        let code = self.inside(class.scope, &class.name, |compiler| {
            compiler.unit.code.documentation = compiler.documentation(&class.body);
            let is_annotation = |one: &Statement| matches!(one.kind, StatementKind::Annotate(..));
            if has_statement(&class.body, &is_annotation) {
                compiler.emit(Op::BuildDict(0));
                compiler.store("__annotations__");
            }
            compiler.block(&class.body)?;
            compiler.none();
            compiler.emit(Op::Return);
            Ok(())
        });
        self.class = outer;
        self.emit(Op::BuildTuple(0));
        self.emit(Op::BuildDict(0));
        self.emit(Op::MakeFunction(code?));
        self.text_constant(&class.name);
        // The classes that it is made from, and arguments with a name.
        self.star_arguments(&class.arguments)?;
        self.emit(Op::MakeClass);
        for _ in &class.decorators {
            self.emit(Op::Call(1));
        }
        self.store(&class.name);
        Ok(())
    }
}

/// Looks for a statement, also in blocks of others.
fn has_statement(block: &[Statement], is_it: &impl Fn(&Statement) -> bool) -> bool {
    block.iter().any(|statement| {
        is_it(statement)
            || match &statement.kind {
                StatementKind::If(_, body, otherwise)
                | StatementKind::While(_, body, otherwise)
                | StatementKind::For(_, _, body, otherwise) => {
                    has_statement(body, is_it) || has_statement(otherwise, is_it)
                }
                StatementKind::With(_, body) => has_statement(body, is_it),
                StatementKind::Try(parts) => has_statement(&parts.body, is_it),
                _ => false,
            }
    })
}

impl Compiler<'_> {
    /// Whether a value never changes, so that it can be made once.
    pub(super) fn fixed(&self, expression: &Expression) -> Option<Value> {
        match &expression.kind {
            ExpressionKind::Constant(constant) => Some(self.value_of(constant)),
            ExpressionKind::Unary(Unary::Minus, inner) => match self.fixed(inner)? {
                value @ (Value::Int(_) | Value::Big(_) | Value::Float(_)) => {
                    self.machine.unary(Unary::Minus, &value).ok()
                }
                _ => None,
            },
            ExpressionKind::Tuple(all) => {
                let all: Option<Vec<Value>> = all.iter().map(|one| self.fixed(one)).collect();
                Some(Value::tuple(all?))
            }
            _ => None,
        }
    }
}

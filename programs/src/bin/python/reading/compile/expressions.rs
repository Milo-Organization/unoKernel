//! Steps for expressions. Each of them leaves one value on the stack.

use super::{Compiler, Result};
use crate::reading::code::Op;
use crate::reading::scopes::{CLASS, Place};
use crate::reading::tree::{
    Argument, Collects, Compare, Comprehension, Expression, ExpressionKind, Piece, Unary,
};
use crate::values::value::Value;
use alloc::vec;
use alloc::vec::Vec;

impl<'a> Compiler<'a> {
    fn all(&mut self, all: &'a [Expression]) -> Result {
        all.iter().try_for_each(|one| self.expression(one))
    }

    /// Jumps if a condition is not true. Returns the jumps.
    pub(super) fn jump_if_false(&mut self, condition: &'a Expression) -> Result<Vec<usize>> {
        match &condition.kind {
            ExpressionKind::Logic(true, all) => {
                let mut jumps = Vec::new();
                for one in all {
                    jumps.extend(self.jump_if_false(one)?);
                }
                Ok(jumps)
            }
            ExpressionKind::Unary(Unary::Not, inner) => {
                self.expression(inner)?;
                Ok(vec![self.emit(Op::JumpIfTrue(0))])
            }
            _ => {
                self.expression(condition)?;
                Ok(vec![self.emit(Op::JumpIfFalse(0))])
            }
        }
    }

    pub(super) fn expression(&mut self, expression: &'a Expression) -> Result {
        let before = core::mem::replace(&mut self.line, expression.line);
        self.expression_kind(expression)?;
        self.line = before;
        Ok(())
    }

    fn expression_kind(&mut self, expression: &'a Expression) -> Result {
        if let Some(value) = self.fixed(expression) {
            self.constant(value);
            return Ok(());
        }
        match &expression.kind {
            ExpressionKind::Constant(constant) => {
                let value = self.value_of(constant);
                self.constant(value);
            }
            ExpressionKind::Name(name) => self.load(name),
            ExpressionKind::Joined(pieces) => self.joined(pieces)?,
            ExpressionKind::Tuple(all) => {
                if has_star(all) {
                    self.star_list(all)?;
                    self.emit(Op::ListToTuple);
                } else {
                    self.all(all)?;
                    self.emit(Op::BuildTuple(all.len() as u32));
                }
            }
            ExpressionKind::List(all) => {
                if has_star(all) {
                    self.star_list(all)?;
                } else {
                    self.all(all)?;
                    self.emit(Op::BuildList(all.len() as u32));
                }
            }
            ExpressionKind::Set(all) => {
                if has_star(all) {
                    self.emit(Op::BuildSet(0));
                    self.star_list(all)?;
                    self.emit(Op::ExtendSet);
                } else {
                    self.all(all)?;
                    self.emit(Op::BuildSet(all.len() as u32));
                }
            }
            ExpressionKind::Dict(items) => self.dictionary(items)?,
            ExpressionKind::Unary(operation, value) => {
                self.expression(value)?;
                self.emit(Op::Unary(*operation));
            }
            ExpressionKind::Binary(operation, left, right) => {
                self.expression(left)?;
                self.expression(right)?;
                self.emit(Op::Binary(*operation));
            }
            ExpressionKind::Logic(is_and, all) => {
                let mut jumps = Vec::new();
                for (place, one) in all.iter().enumerate() {
                    self.expression(one)?;
                    if place + 1 < all.len() {
                        jumps.push(self.emit(if *is_and {
                            Op::JumpIfFalseOrPop(0)
                        } else {
                            Op::JumpIfTrueOrPop(0)
                        }));
                    }
                }
                self.land_all(jumps);
            }
            ExpressionKind::Compare(first, others) => self.comparison(first, others)?,
            ExpressionKind::Choice(parts) => {
                let [condition, value, otherwise] = &**parts;
                let jumps = self.jump_if_false(condition)?;
                self.expression(value)?;
                let end = self.emit(Op::Jump(0));
                self.land_all(jumps);
                self.expression(otherwise)?;
                self.land(end);
            }
            ExpressionKind::Lambda(function) => self.function(function)?,
            ExpressionKind::Call(function, arguments) => self.call(function, arguments)?,
            ExpressionKind::Attribute(value, name) => {
                self.expression(value)?;
                let place = self.name_place(name);
                self.emit(Op::LoadAttribute(place));
            }
            ExpressionKind::Item(value, key) => {
                self.expression(value)?;
                self.expression(key)?;
                self.emit(Op::GetItem);
            }
            ExpressionKind::Slice(parts) => {
                for part in &**parts {
                    match part {
                        Some(part) => self.expression(part)?,
                        None => self.none(),
                    }
                }
                self.emit(Op::BuildSlice);
            }
            ExpressionKind::Star(_) => {
                return Err(self.problem("can't use starred expression here"));
            }
            ExpressionKind::Comprehension(comprehension) => self.comprehension(comprehension)?,
            ExpressionKind::Yield(value) => {
                match value {
                    Some(value) => self.expression(value)?,
                    None => self.none(),
                }
                self.emit(Op::Yield);
            }
            ExpressionKind::YieldFrom(value) => {
                self.expression(value)?;
                self.emit(Op::GetIterator);
                self.none();
                self.emit(Op::YieldFrom);
            }
            ExpressionKind::Named(name, value) => {
                self.expression(value)?;
                self.emit(Op::Copy);
                self.store(name);
            }
        }
        Ok(())
    }

    /// Makes a list out of values, where some have a star.
    fn star_list(&mut self, all: &'a [Expression]) -> Result {
        let plain = all.iter().take_while(|one| !is_star(one)).count();
        self.all(&all[..plain])?;
        self.emit(Op::BuildList(plain as u32));
        for one in &all[plain..] {
            if let ExpressionKind::Star(inner) = &one.kind {
                self.expression(inner)?;
                self.emit(Op::ExtendList);
            } else {
                self.expression(one)?;
                self.emit(Op::AppendList(1));
            }
        }
        Ok(())
    }

    fn dictionary(&mut self, items: &'a [(Option<Expression>, Expression)]) -> Result {
        let plain = items.iter().take_while(|(key, _)| key.is_some()).count();
        for (key, value) in &items[..plain] {
            if let Some(key) = key {
                self.expression(key)?;
            }
            self.expression(value)?;
        }
        self.emit(Op::BuildDict(plain as u32));
        for (key, value) in &items[plain..] {
            if let Some(key) = key {
                self.expression(key)?;
                self.expression(value)?;
                self.emit(Op::AddDict(1));
            } else {
                self.expression(value)?;
                self.emit(Op::ExtendDict);
            }
        }
        Ok(())
    }

    fn comparison(&mut self, first: &'a Expression, others: &'a [(Compare, Expression)]) -> Result {
        self.expression(first)?;
        let mut jumps = Vec::new();
        for (place, (compare, other)) in others.iter().enumerate() {
            self.expression(other)?;
            if place + 1 == others.len() {
                self.emit(Op::Compare(*compare));
                break;
            }
            // The one in the middle is needed again.
            self.emit(Op::Copy);
            self.emit(Op::SinkTwo);
            self.emit(Op::Compare(*compare));
            jumps.push(self.emit(Op::JumpIfFalseOrPop(0)));
        }
        if !jumps.is_empty() {
            let end = self.emit(Op::Jump(0));
            self.land_all(jumps);
            self.emit(Op::Swap);
            self.emit(Op::Pop);
            self.land(end);
        }
        Ok(())
    }

    fn joined(&mut self, pieces: &'a [Piece]) -> Result {
        for piece in pieces {
            match piece {
                Piece::Text(text) => self.text_constant(text),
                Piece::Value {
                    value,
                    conversion,
                    format,
                } => {
                    self.expression(value)?;
                    if let Some(conversion) = conversion {
                        self.emit(Op::Show(*conversion));
                    }
                    if format.is_empty() {
                        self.emit(Op::Show('\0'));
                    } else {
                        self.joined(format)?;
                        self.emit(Op::Format);
                    }
                }
            }
        }
        self.emit(Op::BuildText(pieces.len() as u32));
        Ok(())
    }

    fn call(&mut self, function: &'a Expression, arguments: &'a [Argument]) -> Result {
        if let ExpressionKind::Name(name) = &function.kind
            && &**name == "super"
            && arguments.is_empty()
            && self.short_super()
        {
            return Ok(());
        }
        let is_plain = |argument: &Argument| matches!(argument, Argument::One(_));
        if let ExpressionKind::Name(name) = &function.kind
            && self.scopes.place(self.unit.scope, name) == Place::Global
        {
            // These need to know the names around them.
            match (&**name, arguments) {
                ("locals" | "vars", []) => {
                    self.emit(Op::Locals);
                    return Ok(());
                }
                ("eval" | "exec", [Argument::One(source)]) => {
                    self.load(name);
                    self.expression(source)?;
                    self.emit(Op::Globals);
                    self.emit(Op::Locals);
                    self.emit(Op::Call(3));
                    return Ok(());
                }
                _ => {}
            }
        }
        if let ExpressionKind::Attribute(value, name) = &function.kind
            && arguments.iter().all(is_plain)
        {
            self.expression(value)?;
            let place = self.name_place(name);
            self.emit(Op::LoadMethod(place));
            self.plain_arguments(arguments)?;
            self.emit(Op::CallMethod(arguments.len() as u32));
            return Ok(());
        }
        self.expression(function)?;
        let has_star =
            |argument: &Argument| matches!(argument, Argument::Star(_) | Argument::DoubleStar(_));
        if arguments.iter().any(has_star) {
            self.star_arguments(arguments)?;
            self.emit(Op::CallStar);
            return Ok(());
        }
        let names = self.plain_arguments(arguments)?;
        let count = arguments.len() as u32;
        if names.is_empty() {
            self.emit(Op::Call(count));
        } else {
            let names = self.constant_place(Value::tuple(names));
            self.emit(Op::CallNamed(count, names));
        }
        Ok(())
    }

    /// `super()` without arguments means the class and the first parameter.
    fn short_super(&mut self) -> bool {
        let scope = self.unit.scope;
        let Some(first) = self.scopes.0[scope].locals.first().cloned() else {
            return false;
        };
        let Place::Cell(_) = self.scopes.place(scope, CLASS) else {
            return false;
        };
        let place = self.name_place("super");
        self.emit(Op::LoadGlobal(place));
        self.load(CLASS);
        self.load(&first);
        self.emit(Op::Call(2));
        true
    }

    /// Returns the names of those that have one.
    fn plain_arguments(&mut self, arguments: &'a [Argument]) -> Result<Vec<Value>> {
        let mut names = Vec::new();
        for argument in arguments {
            match argument {
                Argument::One(value) => self.expression(value)?,
                Argument::Named(name, value) => {
                    let name = Value::Text(self.machine.text(name));
                    if names.iter().any(|one: &Value| one.is(&name)) {
                        return Err(self.problem("keyword argument repeated"));
                    }
                    names.push(name);
                    self.expression(value)?;
                }
                Argument::Star(_) | Argument::DoubleStar(_) => {}
            }
        }
        Ok(names)
    }

    /// Leaves a tuple and a dictionary.
    pub(super) fn star_arguments(&mut self, arguments: &'a [Argument]) -> Result {
        self.emit(Op::BuildList(0));
        for argument in arguments {
            match argument {
                Argument::One(value) => {
                    self.expression(value)?;
                    self.emit(Op::AppendList(1));
                }
                Argument::Star(value) => {
                    self.expression(value)?;
                    self.emit(Op::ExtendArguments);
                }
                _ => {}
            }
        }
        self.emit(Op::ListToTuple);
        self.emit(Op::BuildDict(0));
        for argument in arguments {
            match argument {
                Argument::Named(name, value) => {
                    self.text_constant(name);
                    self.expression(value)?;
                    self.emit(Op::AddDict(1));
                }
                Argument::DoubleStar(value) => {
                    self.expression(value)?;
                    self.emit(Op::ExtendNamed);
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// This is a function of its own, which gets the first iterator.
    fn comprehension(&mut self, comprehension: &'a Comprehension) -> Result {
        let name = match comprehension.collects {
            Collects::List => "<listcomp>",
            Collects::Set => "<setcomp>",
            Collects::Dict => "<dictcomp>",
            Collects::Generator => "<genexpr>",
        };
        self.emit(Op::BuildTuple(0));
        self.emit(Op::BuildDict(0));
        let code = self.inside(comprehension.scope, name, |compiler| {
            compiler.unit.code.positional = 1;
            compiler.unit.code.is_generator = comprehension.collects == Collects::Generator;
            let depth = comprehension.loops.len() as u32;
            match comprehension.collects {
                Collects::List => {
                    compiler.emit(Op::BuildList(0));
                }
                Collects::Set => {
                    compiler.emit(Op::BuildSet(0));
                }
                Collects::Dict => {
                    compiler.emit(Op::BuildDict(0));
                }
                Collects::Generator => {}
            }
            compiler.comprehension_loops(comprehension, 0, depth)?;
            if comprehension.collects == Collects::Generator {
                compiler.none();
            }
            compiler.emit(Op::Return);
            Ok(())
        })?;
        self.emit(Op::MakeFunction(code));
        self.expression(&comprehension.loops[0].iterable)?;
        self.emit(Op::GetIterator);
        self.emit(Op::Call(1));
        Ok(())
    }

    fn comprehension_loops(
        &mut self,
        comprehension: &'a Comprehension,
        place: usize,
        depth: u32,
    ) -> Result {
        let Some(part) = comprehension.loops.get(place) else {
            self.expression(&comprehension.item)?;
            // The iterators are between the result and the value.
            match comprehension.collects {
                Collects::List => {
                    self.emit(Op::AppendList(depth + 1));
                }
                Collects::Set => {
                    self.emit(Op::AddSet(depth + 1));
                }
                Collects::Dict => {
                    if let Some(value) = &comprehension.value {
                        self.expression(value)?;
                    }
                    self.emit(Op::AddDict(depth + 1));
                }
                Collects::Generator => {
                    self.emit(Op::Yield);
                    self.emit(Op::Pop);
                }
            }
            return Ok(());
        };
        if place == 0 {
            self.emit(Op::LoadLocal(0));
        } else {
            self.expression(&part.iterable)?;
            self.emit(Op::GetIterator);
        }
        let start = self.here();
        let end = self.emit(Op::ForNext(0));
        self.assign(&part.target)?;
        let mut jumps = Vec::new();
        for condition in &part.conditions {
            jumps.extend(self.jump_if_false(condition)?);
        }
        self.comprehension_loops(comprehension, place + 1, depth)?;
        self.land_all(jumps);
        self.emit(Op::Jump(start));
        self.land(end);
        Ok(())
    }
}

fn is_star(expression: &Expression) -> bool {
    matches!(expression.kind, ExpressionKind::Star(_))
}

fn has_star(all: &[Expression]) -> bool {
    all.iter().any(is_star)
}

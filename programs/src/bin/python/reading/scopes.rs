//! Works out where names live: in a function, in the one around it, or at the top.

use super::tokens::Problem;
use super::tree::{
    Argument, Comprehension, Expression, ExpressionKind, Function, Name, Pattern, Piece, Statement,
    StatementKind,
};
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScopeKind {
    /// Names live in a dictionary that everyone at the top shares.
    Module,
    /// Names live in a dictionary of the class. Functions in it do not see them.
    Class,
    Function,
    Comprehension,
}

#[derive(Clone, Copy, Default)]
struct Use {
    is_assigned: bool,
    is_global: bool,
    is_nonlocal: bool,
}

/// Where to find a name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Local(u32),
    /// Shared with functions inside of this one, or outside.
    Cell(u32),
    Global,
    /// In the dictionary of the class, or else at the top.
    Name,
    /// In the dictionary of the class, or else in a cell.
    NameOrCell(u32),
}

pub struct Scope {
    pub kind: ScopeKind,
    parent: usize,
    names: BTreeMap<Name, Use>,
    /// Names that have a slot, with the parameters first.
    pub locals: Vec<Name>,
    /// Those that functions in here use as well.
    pub cells: Vec<Name>,
    /// Those that belong to a function around this one.
    pub free: Vec<Name>,
    pub is_generator: bool,
}

pub struct Scopes(pub Vec<Scope>);

/// The only argument of the hidden function that a comprehension is.
const ITERATOR: &str = ".0";

struct Walker {
    scopes: Vec<Scope>,
    now: usize,
}

type Result = core::result::Result<(), Problem>;

/// The name that `super()` needs. It stands for the class around a function.
pub const CLASS: &str = "__class__";

impl Scopes {
    /// `count` is what the parser has said.
    pub fn of(
        block: &[Statement],
        count: usize,
        kind: ScopeKind,
    ) -> core::result::Result<Self, Problem> {
        let mut walker = Walker {
            scopes: Vec::with_capacity(count),
            now: 0,
        };
        for _ in 0..count {
            walker.scopes.push(Scope {
                kind,
                parent: 0,
                names: BTreeMap::new(),
                locals: Vec::new(),
                cells: Vec::new(),
                free: Vec::new(),
                is_generator: false,
            });
        }
        walker.block(block)?;
        for scope in 0..count {
            walker.find_owners(scope)?;
        }
        Ok(Self(walker.scopes))
    }

    pub fn place(&self, scope: usize, name: &str) -> Place {
        let scope = &self.0[scope];
        let position = |all: &[Name]| all.iter().position(|one| &**one == name).map(|p| p as u32);
        let used = scope.names.get(name).copied().unwrap_or_default();
        if used.is_global {
            return Place::Global;
        }
        let cell = position(&scope.cells)
            .or_else(|| position(&scope.free).map(|place| place + scope.cells.len() as u32));
        match (scope.kind, cell) {
            (ScopeKind::Module, _) => Place::Global,
            (ScopeKind::Class, Some(cell)) if !used.is_assigned && !used.is_nonlocal => {
                Place::NameOrCell(cell)
            }
            (ScopeKind::Class, Some(cell)) if used.is_nonlocal => Place::Cell(cell),
            (ScopeKind::Class, _) => Place::Name,
            (_, Some(cell)) => Place::Cell(cell),
            (_, None) => position(&scope.locals).map_or(Place::Global, Place::Local),
        }
    }
}

impl Walker {
    /// Finds out whose names a scope uses that are not its own.
    fn find_owners(&mut self, scope: usize) -> Result {
        let names: Vec<(Name, Use)> = self.scopes[scope]
            .names
            .iter()
            .filter(|(_, used)| !used.is_global && (!used.is_assigned || used.is_nonlocal))
            .map(|(name, used)| (name.clone(), *used))
            .collect();
        for (name, used) in names {
            // The first scope has nothing around it, even if `exec` got names for it.
            if scope == 0 {
                continue;
            }
            let mut between = Vec::new();
            let mut at = scope;
            let owner = loop {
                between.push(at);
                at = self.scopes[at].parent;
                let other = &self.scopes[at];
                match other.kind {
                    _ if at == 0 => break None,
                    ScopeKind::Class if &*name == CLASS => break Some(at),
                    ScopeKind::Class => {}
                    _ => match other.names.get(&name) {
                        Some(used) if used.is_global => break None,
                        Some(used) if used.is_assigned && !used.is_nonlocal => break Some(at),
                        _ => {}
                    },
                }
            };
            let Some(owner) = owner else {
                if used.is_nonlocal {
                    let message = format!("no binding for nonlocal '{name}' found");
                    return Err(Problem::new(1, message));
                }
                continue;
            };
            let add = |all: &mut Vec<Name>| {
                if !all.contains(&name) {
                    all.push(name.clone());
                }
            };
            add(&mut self.scopes[owner].cells);
            for scope in between {
                add(&mut self.scopes[scope].free);
            }
        }
        Ok(())
    }

    fn used(&mut self, name: &Name) -> &mut Use {
        self.scopes[self.now].names.entry(name.clone()).or_default()
    }

    fn assign(&mut self, name: &Name) {
        let used = self.used(name);
        used.is_assigned = true;
        if used.is_global || used.is_nonlocal {
            return;
        }
        let scope = &mut self.scopes[self.now];
        let has_slots = matches!(scope.kind, ScopeKind::Function | ScopeKind::Comprehension);
        if has_slots && !scope.locals.contains(name) {
            scope.locals.push(name.clone());
        }
    }

    fn inside(
        &mut self,
        scope: usize,
        kind: ScopeKind,
        action: impl FnOnce(&mut Self) -> Result,
    ) -> Result {
        let before = core::mem::replace(&mut self.now, scope);
        self.scopes[scope].kind = kind;
        self.scopes[scope].parent = before;
        let result = action(self);
        self.now = before;
        result
    }

    fn block(&mut self, block: &[Statement]) -> Result {
        block
            .iter()
            .try_for_each(|statement| self.statement(statement))
    }

    fn all(&mut self, all: &[Expression]) -> Result {
        all.iter().try_for_each(|one| self.expression(one))
    }

    fn statement(&mut self, statement: &Statement) -> Result {
        match &statement.kind {
            StatementKind::Expression(value) => self.expression(value)?,
            StatementKind::Assign(targets, value) => {
                self.expression(value)?;
                for target in targets {
                    self.target(target)?;
                }
            }
            StatementKind::ChangeAssign(_, target, value) => {
                self.expression(value)?;
                self.expression(target)?;
                self.target(target)?;
            }
            StatementKind::Annotate(target, _, value) => {
                if let Some(value) = value {
                    self.expression(value)?;
                }
                self.target(target)?;
            }
            StatementKind::Delete(targets) => {
                for target in targets {
                    self.target(target)?;
                }
            }
            StatementKind::Pass | StatementKind::Break | StatementKind::Continue => {}
            StatementKind::Return(value) => {
                if let Some(value) = value {
                    self.expression(value)?;
                }
            }
            StatementKind::Raise(error, cause) => {
                for value in error.iter().chain(cause) {
                    self.expression(value)?;
                }
            }
            StatementKind::Assert(condition, message) => {
                self.expression(condition)?;
                if let Some(message) = message {
                    self.expression(message)?;
                }
            }
            StatementKind::Global(names) => {
                for name in names {
                    self.check_early(statement.line, name, "global")?;
                    self.used(name).is_global = true;
                }
            }
            StatementKind::Nonlocal(names) => {
                for name in names {
                    self.check_early(statement.line, name, "nonlocal")?;
                    if self.scopes[self.now].kind == ScopeKind::Module {
                        let message = "nonlocal declaration not allowed at module level";
                        return Err(Problem::new(statement.line, message));
                    }
                    self.used(name).is_nonlocal = true;
                }
            }
            StatementKind::Import(modules) => {
                for (module, name) in modules {
                    let first: Name = module.split('.').next().unwrap_or("").into();
                    self.assign(name.as_ref().unwrap_or(&first));
                }
            }
            StatementKind::ImportFrom(_, _, names) => {
                for (name, other) in names.iter().flatten() {
                    self.assign(other.as_ref().unwrap_or(name));
                }
            }
            StatementKind::If(condition, body, otherwise)
            | StatementKind::While(condition, body, otherwise) => {
                self.expression(condition)?;
                self.block(body)?;
                self.block(otherwise)?;
            }
            StatementKind::For(target, iterable, body, otherwise) => {
                self.expression(iterable)?;
                self.target(target)?;
                self.block(body)?;
                self.block(otherwise)?;
            }
            StatementKind::Try(parts) => {
                self.block(&parts.body)?;
                for handler in &parts.handlers {
                    if let Some(class) = &handler.class {
                        self.expression(class)?;
                    }
                    if let Some(name) = &handler.name {
                        self.assign(name);
                    }
                    self.block(&handler.body)?;
                }
                self.block(&parts.otherwise)?;
                self.block(&parts.finally)?;
            }
            StatementKind::With(items, body) => {
                for (value, target) in items {
                    self.expression(value)?;
                    if let Some(target) = target {
                        self.target(target)?;
                    }
                }
                self.block(body)?;
            }
            StatementKind::Function(function) => {
                self.all(&function.decorators)?;
                self.function(function)?;
                self.assign(&function.name);
            }
            StatementKind::Class(class) => {
                self.all(&class.decorators)?;
                self.arguments(&class.arguments)?;
                self.inside(class.scope, ScopeKind::Class, |walker| {
                    walker.block(&class.body)
                })?;
                self.assign(&class.name);
            }
            StatementKind::Match(subject, cases) => {
                self.expression(subject)?;
                for case in cases {
                    self.pattern(&case.pattern)?;
                    if let Some(condition) = &case.condition {
                        self.expression(condition)?;
                    }
                    self.block(&case.body)?;
                }
            }
        }
        Ok(())
    }

    /// `global` has to come before the name is used.
    fn check_early(&mut self, line: u32, name: &Name, word: &str) -> Result {
        let is_module = self.scopes[self.now].kind == ScopeKind::Module;
        let used = self.scopes[self.now].names.get(name);
        if used.is_some_and(|used| !used.is_global && !used.is_nonlocal) && !is_module {
            let message = format!("name '{name}' is used prior to {word} declaration");
            return Err(Problem::new(line, message));
        }
        Ok(())
    }

    fn target(&mut self, target: &Expression) -> Result {
        match &target.kind {
            ExpressionKind::Name(name) => {
                self.assign(name);
                Ok(())
            }
            ExpressionKind::Tuple(all) | ExpressionKind::List(all) => {
                all.iter().try_for_each(|one| self.target(one))
            }
            ExpressionKind::Star(inner) => self.target(inner),
            _ => self.expression(target),
        }
    }

    fn arguments(&mut self, arguments: &[Argument]) -> Result {
        arguments.iter().try_for_each(|argument| match argument {
            Argument::One(value)
            | Argument::Star(value)
            | Argument::Named(_, value)
            | Argument::DoubleStar(value) => self.expression(value),
        })
    }

    fn function(&mut self, function: &Function) -> Result {
        let parameters = &function.parameters;
        for parameter in parameters.positional.iter().chain(&parameters.named_only) {
            if let Some(default) = &parameter.default {
                self.expression(default)?;
            }
        }
        self.inside(function.scope, ScopeKind::Function, |walker| {
            // The order is the one that arguments get filled in.
            for parameter in parameters.positional.iter().chain(&parameters.named_only) {
                walker.assign(&parameter.name);
            }
            for name in parameters.star.iter().chain(&parameters.double_star) {
                walker.assign(name);
            }
            walker.block(&function.body)
        })
    }

    fn pattern(&mut self, pattern: &Pattern) -> Result {
        match pattern {
            Pattern::Any(name) | Pattern::Star(name) => {
                if let Some(name) = name {
                    self.assign(name);
                }
                Ok(())
            }
            Pattern::Value(value) | Pattern::Same(value) => self.expression(value),
            Pattern::Sequence(all) | Pattern::Or(all) => {
                all.iter().try_for_each(|one| self.pattern(one))
            }
            Pattern::Mapping(items, rest) => {
                for (key, value) in items {
                    self.expression(key)?;
                    self.pattern(value)?;
                }
                if let Some(rest) = rest {
                    self.assign(rest);
                }
                Ok(())
            }
            Pattern::Class(class, positional, named) => {
                self.expression(class)?;
                positional.iter().try_for_each(|one| self.pattern(one))?;
                named.iter().try_for_each(|(_, one)| self.pattern(one))
            }
            Pattern::As(inner, name) => {
                self.pattern(inner)?;
                self.assign(name);
                Ok(())
            }
        }
    }

    fn pieces(&mut self, pieces: &[Piece]) -> Result {
        for piece in pieces {
            if let Piece::Value { value, format, .. } = piece {
                self.expression(value)?;
                self.pieces(format)?;
            }
        }
        Ok(())
    }

    fn expression(&mut self, expression: &Expression) -> Result {
        match &expression.kind {
            ExpressionKind::Constant(_) => {}
            ExpressionKind::Name(name) => {
                self.used(name);
                if &**name == "super" {
                    self.used(&CLASS.into());
                }
            }
            ExpressionKind::Joined(pieces) => self.pieces(pieces)?,
            ExpressionKind::Tuple(all)
            | ExpressionKind::List(all)
            | ExpressionKind::Set(all)
            | ExpressionKind::Logic(_, all) => self.all(all)?,
            ExpressionKind::Dict(items) => {
                for (key, value) in items {
                    if let Some(key) = key {
                        self.expression(key)?;
                    }
                    self.expression(value)?;
                }
            }
            ExpressionKind::Unary(_, value)
            | ExpressionKind::Attribute(value, _)
            | ExpressionKind::Star(value) => self.expression(value)?,
            ExpressionKind::Binary(_, left, right) | ExpressionKind::Item(left, right) => {
                self.expression(left)?;
                self.expression(right)?;
            }
            ExpressionKind::Compare(first, others) => {
                self.expression(first)?;
                for (_, other) in others {
                    self.expression(other)?;
                }
            }
            ExpressionKind::Choice(parts) => self.all(&parts[..])?,
            ExpressionKind::Lambda(function) => self.function(function)?,
            ExpressionKind::Call(function, arguments) => {
                self.expression(function)?;
                self.arguments(arguments)?;
            }
            ExpressionKind::Slice(parts) => {
                for part in parts.iter().flatten() {
                    self.expression(part)?;
                }
            }
            ExpressionKind::Comprehension(comprehension) => self.comprehension(comprehension)?,
            ExpressionKind::Yield(value) => {
                self.generator(expression.line)?;
                if let Some(value) = value {
                    self.expression(value)?;
                }
            }
            ExpressionKind::YieldFrom(value) => {
                self.generator(expression.line)?;
                self.expression(value)?;
            }
            ExpressionKind::Named(name, value) => {
                self.expression(value)?;
                // It belongs to whatever is around the comprehension.
                self.used(name);
                let before = self.now;
                while self.scopes[self.now].kind == ScopeKind::Comprehension {
                    self.now = self.scopes[self.now].parent;
                }
                self.assign(name);
                self.now = before;
            }
        }
        Ok(())
    }

    fn generator(&mut self, line: u32) -> Result {
        let scope = &mut self.scopes[self.now];
        if scope.kind != ScopeKind::Function {
            return Err(Problem::new(line, "'yield' outside function"));
        }
        scope.is_generator = true;
        Ok(())
    }

    fn comprehension(&mut self, comprehension: &Comprehension) -> Result {
        // The first one is worked out before anything else happens.
        self.expression(&comprehension.loops[0].iterable)?;
        self.inside(comprehension.scope, ScopeKind::Comprehension, |walker| {
            walker.assign(&ITERATOR.into());
            for (place, part) in comprehension.loops.iter().enumerate() {
                if place > 0 {
                    walker.expression(&part.iterable)?;
                }
                walker.target(&part.target)?;
                walker.all(&part.conditions)?;
            }
            walker.expression(&comprehension.item)?;
            if let Some(value) = &comprehension.value {
                walker.expression(value)?;
            }
            Ok(())
        })
    }
}

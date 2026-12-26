//! Turns the syntax tree into steps for the machine.

mod blocks;
mod expressions;
mod patterns;
mod statements;

use super::code::{Code, Op};
use super::scopes::{Place, ScopeKind, Scopes};
use super::tokens::Problem;
use super::tree::{Constant, Expression, ExpressionKind, Function, Name, Statement, StatementKind};
use crate::running::machine::Machine;
use crate::values::big::Big;
use crate::values::value::Value;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use blocks::Around;

type Result<T = ()> = core::result::Result<T, Problem>;

/// How a piece of source text gets run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Module,
    /// Like at the prompt: values that nobody uses are shown.
    Prompt,
    /// Names get looked up in a dictionary first, for `exec` and `eval`.
    Names,
}

/// The code that is in progress for one function, class or module.
struct Unit<'a> {
    scope: usize,
    code: Code,
    around: Vec<Around<'a>>,
    /// Jumps out of loops: the number of the loop, and the step.
    breaks: Vec<(usize, usize)>,
    loops: usize,
}

pub struct Compiler<'a> {
    machine: &'a Machine,
    scopes: Scopes,
    unit: Unit<'a>,
    file: Rc<str>,
    line: u32,
    mode: Mode,
    /// The class around the code, for names that begin with `__`.
    class: Option<Name>,
}

pub fn compile(
    machine: &Machine,
    block: &[Statement],
    scopes: usize,
    file: &str,
    mode: Mode,
) -> Result<Rc<Code>> {
    let kind = if mode == Mode::Names {
        ScopeKind::Class
    } else {
        ScopeKind::Module
    };
    let scopes = Scopes::of(block, scopes, kind)?;
    let file: Rc<str> = file.into();
    let mut compiler = Compiler {
        machine,
        unit: Unit::new(machine, 0, "<module>", "", &file, 1),
        scopes,
        file,
        line: 1,
        mode,
        class: None,
    };
    compiler.unit.code.documentation = compiler.documentation(block);
    compiler.block(block)?;
    compiler.constant(Value::None);
    compiler.emit(Op::Return);
    Ok(Rc::new(compiler.unit.code))
}

/// One expression, whose value the code returns.
pub fn compile_expression(
    machine: &Machine,
    expression: &Expression,
    scopes: usize,
    file: &str,
    mode: Mode,
) -> Result<Rc<Code>> {
    let statement = Statement {
        line: expression.line,
        kind: StatementKind::Return(Some(expression.clone())),
    };
    let kind = if mode == Mode::Names {
        ScopeKind::Class
    } else {
        ScopeKind::Module
    };
    let scopes = Scopes::of(&[statement], scopes, kind)?;
    let file: Rc<str> = file.into();
    let mut compiler = Compiler {
        machine,
        unit: Unit::new(machine, 0, "<module>", "", &file, 1),
        scopes,
        file,
        line: 1,
        mode,
        class: None,
    };
    compiler.expression(expression)?;
    compiler.emit(Op::Return);
    Ok(Rc::new(compiler.unit.code))
}

impl Unit<'_> {
    fn new(
        machine: &Machine,
        scope: usize,
        name: &str,
        outside: &str,
        file: &Rc<str>,
        line: u32,
    ) -> Self {
        let full_name = format!("{outside}{name}");
        let code = Code {
            name: machine.text(name),
            full_name: machine.text(&full_name),
            file: file.clone(),
            first_line: line,
            ops: Vec::new(),
            lines: Vec::new(),
            constants: Vec::new(),
            names: Vec::new(),
            codes: Vec::new(),
            locals: Vec::new(),
            hidden: 0,
            positional: 0,
            positional_only: 0,
            named_only: 0,
            has_star: false,
            has_double_star: false,
            cells: Vec::new(),
            cell_parameters: Vec::new(),
            free: Vec::new(),
            free_names: Vec::new(),
            is_generator: false,
            documentation: None,
            annotations: Vec::new(),
        };
        Self {
            scope,
            code,
            around: Vec::new(),
            breaks: Vec::new(),
            loops: 0,
        }
    }
}

impl<'a> Compiler<'a> {
    fn emit(&mut self, op: Op) -> usize {
        let code = &mut self.unit.code;
        code.ops.push(op);
        code.lines.push(self.line);
        code.ops.len() - 1
    }

    fn here(&self) -> u32 {
        self.unit.code.ops.len() as u32
    }

    /// Lets a jump from before go to the next step.
    fn land(&mut self, place: usize) {
        let here = self.here();
        match &mut self.unit.code.ops[place] {
            Op::Jump(to)
            | Op::JumpIfFalse(to)
            | Op::JumpIfTrue(to)
            | Op::JumpIfFalseOrPop(to)
            | Op::JumpIfTrueOrPop(to)
            | Op::ForNext(to)
            | Op::Handle(to)
            | Op::HandleBelow(to) => *to = here,
            _ => {}
        }
    }

    fn land_all(&mut self, places: Vec<usize>) {
        for place in places {
            self.land(place);
        }
    }

    fn problem(&self, message: impl Into<String>) -> Problem {
        Problem::new(self.line, message)
    }

    fn constant_place(&mut self, value: Value) -> u32 {
        let constants = &mut self.unit.code.constants;
        if matches!(value, Value::None)
            && let Some(place) = constants.iter().position(|one| matches!(one, Value::None))
        {
            return place as u32;
        }
        constants.push(value);
        constants.len() as u32 - 1
    }

    fn constant(&mut self, value: Value) {
        let place = self.constant_place(value);
        self.emit(Op::Constant(place));
    }

    fn text_constant(&mut self, text: &str) {
        let text = Value::Text(self.machine.text(text));
        self.constant(text);
    }

    fn value_of(&self, constant: &Constant) -> Value {
        match constant {
            Constant::None => Value::None,
            Constant::True => Value::Bool(true),
            Constant::False => Value::Bool(false),
            Constant::Dots => Value::Dots,
            Constant::Int(digits, base) => Big::parse(digits, *base).into(),
            Constant::Float(number) => Value::Float(*number),
            Constant::Text(text) => Value::Text(self.machine.text(text)),
            Constant::Bytes(bytes) => Value::Bytes(Rc::new(bytes.to_vec())),
        }
    }

    /// A name that begins with `__` belongs to the class that it is written in.
    fn own_name(&self, name: &str) -> String {
        match &self.class {
            Some(class) if name.starts_with("__") && !name.ends_with("__") => {
                format!("_{}{name}", class.trim_start_matches('_'))
            }
            _ => name.into(),
        }
    }

    fn name_place(&mut self, name: &str) -> u32 {
        let name = self.machine.text(&self.own_name(name));
        let names = &mut self.unit.code.names;
        if let Some(place) = names.iter().position(|one| Rc::ptr_eq(one, &name)) {
            return place as u32;
        }
        names.push(name);
        names.len() as u32 - 1
    }

    /// A new slot without a name.
    fn hidden(&mut self) -> u32 {
        let code = &mut self.unit.code;
        code.hidden += 1;
        code.slots() as u32 - 1
    }

    fn load(&mut self, name: &str) {
        let op = match self.scopes.place(self.unit.scope, name) {
            Place::Local(slot) => Op::LoadLocal(slot),
            Place::Cell(cell) => Op::LoadCell(cell),
            Place::Global => Op::LoadGlobal(self.name_place(name)),
            Place::Name => Op::LoadName(self.name_place(name)),
            Place::NameOrCell(cell) => Op::LoadNameOrCell(self.name_place(name), cell),
        };
        self.emit(op);
    }

    fn store(&mut self, name: &str) {
        let op = match self.scopes.place(self.unit.scope, name) {
            Place::Local(slot) => Op::StoreLocal(slot),
            Place::Cell(cell) => Op::StoreCell(cell),
            Place::Global => Op::StoreGlobal(self.name_place(name)),
            Place::Name | Place::NameOrCell(_) => Op::StoreName(self.name_place(name)),
        };
        self.emit(op);
    }

    fn delete(&mut self, name: &str) {
        let op = match self.scopes.place(self.unit.scope, name) {
            Place::Local(slot) => Op::DeleteLocal(slot),
            Place::Cell(cell) => Op::DeleteCell(cell),
            Place::Global => Op::DeleteGlobal(self.name_place(name)),
            Place::Name | Place::NameOrCell(_) => Op::DeleteName(self.name_place(name)),
        };
        self.emit(op);
    }

    /// The text at the start of a function, class or module, which says what it does.
    fn documentation(&self, block: &[Statement]) -> Option<Rc<crate::values::text::Text>> {
        let first = &block.first()?.kind;
        if let StatementKind::Expression(expression) = first
            && let ExpressionKind::Constant(Constant::Text(text)) = &expression.kind
        {
            return Some(self.machine.text(text));
        }
        None
    }

    /// Compiles something with names of its own. Returns its place in the list of codes.
    fn inside(
        &mut self,
        scope: usize,
        name: &str,
        action: impl FnOnce(&mut Self) -> Result,
    ) -> Result<u32> {
        let outside = match self.scopes.0[self.unit.scope].kind {
            ScopeKind::Module => String::new(),
            ScopeKind::Class if self.class.is_none() => String::new(),
            ScopeKind::Class => format!("{}.", self.unit.code.full_name.as_str()),
            _ => format!("{}.<locals>.", self.unit.code.full_name.as_str()),
        };
        let mut unit = Unit::new(self.machine, scope, name, &outside, &self.file, self.line);
        let own = &self.scopes.0[scope];
        let texts = |all: &[Name]| all.iter().map(|name| self.machine.text(name)).collect();
        unit.code.locals = texts(&own.locals);
        unit.code.cells = texts(&own.cells);
        unit.code.free_names = texts(&own.free);
        unit.code.is_generator = own.is_generator;
        for (slot, name) in own.locals.iter().enumerate() {
            if let Some(cell) = own.cells.iter().position(|cell| cell == name) {
                unit.code.cell_parameters.push((slot as u32, cell as u32));
            }
        }
        let outer = &self.scopes.0[self.unit.scope];
        for name in &own.free {
            let position = |all: &[Name]| all.iter().position(|one| one == name);
            let place = position(&outer.cells)
                .or_else(|| position(&outer.free).map(|place| place + outer.cells.len()));
            unit.code.free.push(place.unwrap_or(0) as u32);
        }
        let before = core::mem::replace(&mut self.unit, unit);
        let result = action(self);
        let mut unit = core::mem::replace(&mut self.unit, before);
        result?;
        let parameters = unit.code.parameters() as u32;
        unit.code
            .cell_parameters
            .retain(|(slot, _)| *slot < parameters);
        self.unit.code.codes.push(Rc::new(unit.code));
        Ok(self.unit.code.codes.len() as u32 - 1)
    }

    /// Leaves the function on the stack.
    fn function(&mut self, function: &'a Function) -> Result {
        let parameters = &function.parameters;
        let defaults: Vec<&Expression> = parameters
            .positional
            .iter()
            .filter_map(|parameter| parameter.default.as_ref())
            .collect();
        for default in &defaults {
            self.expression(default)?;
        }
        self.emit(Op::BuildTuple(defaults.len() as u32));
        let mut count = 0;
        for parameter in &parameters.named_only {
            if let Some(default) = &parameter.default {
                self.text_constant(&parameter.name);
                self.expression(default)?;
                count += 1;
            }
        }
        self.emit(Op::BuildDict(count));
        let place = self.inside(function.scope, &function.name, |compiler| {
            let code = &mut compiler.unit.code;
            code.positional = parameters.positional.len();
            code.positional_only = parameters.positional_only;
            code.named_only = parameters.named_only.len();
            code.has_star = parameters.star.is_some();
            code.has_double_star = parameters.double_star.is_some();
            compiler.unit.code.documentation = compiler.documentation(&function.body);
            let machine = compiler.machine;
            let annotations = parameters.annotations.iter();
            compiler.unit.code.annotations = annotations
                .map(|(name, text)| (machine.text(name), machine.text(text)))
                .collect();
            compiler.block(&function.body)?;
            compiler.constant(Value::None);
            compiler.emit(Op::Return);
            Ok(())
        })?;
        self.emit(Op::MakeFunction(place));
        Ok(())
    }
}

//! Runs the steps of a function, one after the other.

use super::big::Big;
use super::code::{Code, Op};
use super::dict::{Dict, SharedDict};
use super::machine::Machine;
use super::text::Text;
use super::tree::{Binary, Compare};
use super::value::*;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

/// A function that runs, or one that can go on later.
pub struct Frame {
    pub code: Rc<Code>,
    pub globals: SharedDict,
    /// The names of a class while its body runs, or those that `exec` got.
    pub names: Option<SharedDict>,
    /// What `__prepare__` made for the body of a class, if that is no plain dictionary.
    pub space: Option<Value>,
    /// Begins with the slots of the function.
    pub stack: Vec<Value>,
    pub cells: Vec<SharedCell>,
    pub handlers: Vec<Handler>,
    pub at: usize,
    /// The exceptions that it handles, while it waits.
    pub handled: Vec<Value>,
}

/// Where to go on if something fails.
#[derive(Clone, Copy)]
pub struct Handler {
    target: u32,
    height: usize,
    handled: usize,
}

pub enum Exit {
    Return(Value),
    Yield(Value),
}

/// What a generator has done.
pub enum Step {
    Yielded(Value),
    Returned(Value),
}

impl Frame {
    fn pop(&mut self) -> Value {
        self.stack.pop().unwrap_or(Value::Missing)
    }

    fn push(&mut self, value: Value) {
        self.stack.push(value);
    }

    fn top(&self) -> &Value {
        self.below(0)
    }

    fn below(&self, depth: usize) -> &Value {
        let place = self.stack.len().wrapping_sub(depth + 1);
        self.stack.get(place).unwrap_or(&Value::Missing)
    }

    fn take(&mut self, count: usize) -> Vec<Value> {
        self.stack.split_off(self.stack.len() - count)
    }
}

impl Machine {
    /// Runs a frame until it returns something. `sent` is for one that waits.
    pub fn run(&self, frame: &mut Frame, sent: Option<Outcome>) -> Outcome<Exit> {
        let outside = self.globals.replace(frame.globals.clone());
        let result = self.run_inside(frame, sent);
        self.globals.replace(outside);
        result
    }

    fn run_inside(&self, frame: &mut Frame, sent: Option<Outcome>) -> Outcome<Exit> {
        let code = frame.code.clone();
        let before = self.handled.borrow().len();
        self.handled.borrow_mut().append(&mut frame.handled);
        let mut failed = match sent {
            Some(Ok(value)) => {
                frame.push(value);
                None
            }
            Some(Err(error)) => Some(error),
            None => None,
        };
        loop {
            let error = match failed.take() {
                Some(error) => error,
                None => match self.steps(frame, &code, before) {
                    Ok(exit) => {
                        frame.handled = self.handled.borrow_mut().split_off(before);
                        return Ok(exit);
                    }
                    Err(error) => error,
                },
            };
            self.note(&error, &code, frame.at.saturating_sub(1));
            let Some(handler) = frame.handlers.pop() else {
                self.handled.borrow_mut().truncate(before);
                return Err(error);
            };
            self.handled.borrow_mut().truncate(before + handler.handled);
            frame.stack.truncate(handler.height);
            frame.push(error);
            frame.at = handler.target as usize;
        }
    }

    /// Remembers where an exception came through.
    #[cold]
    fn note(&self, error: &Value, code: &Rc<Code>, at: usize) {
        let Value::Instance(instance) = error else {
            return;
        };
        let mut trace = instance.trace.borrow_mut();
        if trace.is_empty()
            && let Some(context) = self.handled.borrow().last()
            && !context.is(error)
        {
            let mut fields = instance.fields.borrow_mut();
            if fields.text(&self.names.context).is_none() {
                fields.set_text(&self.names.context, context.clone());
            }
        }
        if let Some(Op::PassOn | Op::RaiseAgain) = code.ops.get(at) {
            return;
        }
        trace.push(Trace {
            file: code.file.clone(),
            line: code.line_at(at),
            name: code.name.clone(),
        });
    }

    #[cold]
    fn no_local(&self, name: &Rc<Text>) -> Value {
        let name = name.as_str();
        self.error(
            "UnboundLocalError",
            format!(
                "cannot access local variable '{name}' where it is not associated with a value"
            ),
        )
    }

    #[cold]
    fn no_name(&self, name: &Rc<Text>) -> Value {
        self.error(
            "NameError",
            format!("name '{}' is not defined", name.as_str()),
        )
    }

    fn global(&self, frame: &Frame, name: &Rc<Text>) -> Outcome {
        if let Some(value) = frame.globals.borrow().text(name) {
            return Ok(value.clone());
        }
        if let Some(value) = self.builtins.borrow().text(name) {
            return Ok(value.clone());
        }
        if let "bytearray" | "complex" = name.as_str() {
            // These are written in Python, and few programs need them.
            let module = self.text(&format!("_{}", name.as_str()));
            let module = self.import(&module, &frame.globals, true)?;
            let class = self.attribute(&module, name)?;
            self.builtins.borrow_mut().set_text(name, class.clone());
            return Ok(class);
        }
        Err(self.no_name(name))
    }

    fn cell(&self, frame: &Frame, code: &Code, cell: u32) -> Outcome {
        let cell = cell as usize;
        let value = frame.cells[cell].borrow().clone();
        if value.is_missing() {
            let own = code.cells.get(cell);
            return Err(match own {
                Some(name) => self.no_local(name),
                None => {
                    let name = code.free_names[cell - code.cells.len()].as_str();
                    self.error(
                        "NameError",
                        format!(
                            "cannot access free variable '{name}' where it is not associated with a value in enclosing scope"
                        ),
                    )
                }
            });
        }
        Ok(value)
    }

    fn steps(&self, frame: &mut Frame, code: &Rc<Code>, handled: usize) -> Outcome<Exit> {
        let ops = &code.ops[..];
        loop {
            let op = ops[frame.at];
            frame.at += 1;
            match op {
                Op::Nothing => {}
                Op::Constant(place) => {
                    let value = code.constants[place as usize].clone();
                    frame.push(value);
                }
                Op::Pop => {
                    frame.pop();
                }
                Op::Copy => {
                    let value = frame.top().clone();
                    frame.push(value);
                }
                Op::CopyTwo => {
                    let (one, two) = (frame.below(1).clone(), frame.top().clone());
                    frame.push(one);
                    frame.push(two);
                }
                Op::Swap => {
                    let length = frame.stack.len();
                    frame.stack.swap(length - 1, length - 2);
                }
                Op::SinkTwo => {
                    let length = frame.stack.len();
                    frame.stack[length - 3..].rotate_right(1);
                }
                Op::LoadLocal(slot) => {
                    let value = frame.stack[slot as usize].clone();
                    if value.is_missing() {
                        let name = code.locals.get(slot as usize);
                        return Err(match name {
                            Some(name) => self.no_local(name),
                            None => self.type_error("nothing here"),
                        });
                    }
                    frame.push(value);
                }
                Op::StoreLocal(slot) => {
                    let value = frame.pop();
                    frame.stack[slot as usize] = value;
                }
                Op::DeleteLocal(slot) => {
                    let place = &mut frame.stack[slot as usize];
                    if core::mem::replace(place, Value::Missing).is_missing() {
                        return Err(self.no_local(&code.locals[slot as usize]));
                    }
                }
                Op::LoadCell(cell) => {
                    let value = self.cell(frame, code, cell)?;
                    frame.push(value);
                }
                Op::StoreCell(cell) => {
                    let value = frame.pop();
                    // The old value can have code that runs when it goes away.
                    let old = frame.cells[cell as usize].replace(value);
                    drop(old);
                }
                Op::DeleteCell(cell) => {
                    self.cell(frame, code, cell)?;
                    frame.cells[cell as usize].replace(Value::Missing);
                }
                Op::LoadGlobal(name) => {
                    let value = self.global(frame, &code.names[name as usize])?;
                    frame.push(value);
                }
                Op::StoreGlobal(name) => {
                    let value = frame.pop();
                    let name = &code.names[name as usize];
                    let old = {
                        let mut globals = frame.globals.borrow_mut();
                        match globals.find_text(name) {
                            Some(place) => globals.set(place, value),
                            None => {
                                globals.set_text(name, value);
                                Value::None
                            }
                        }
                    };
                    drop(old);
                }
                Op::DeleteGlobal(name) => {
                    let name = &code.names[name as usize];
                    let old = frame.globals.borrow_mut().remove_text(name);
                    if old.is_none() {
                        return Err(self.no_name(name));
                    }
                }
                Op::LoadName(name) => {
                    let name = &code.names[name as usize];
                    let names = frame.names.as_ref();
                    let found = names.and_then(|names| names.borrow().text(name).cloned());
                    let value = match found {
                        Some(value) => value,
                        None => self.global(frame, name)?,
                    };
                    frame.push(value);
                }
                Op::LoadNameOrCell(name, cell) => {
                    let name = &code.names[name as usize];
                    let names = frame.names.as_ref();
                    let found = names.and_then(|names| names.borrow().text(name).cloned());
                    let value = match found {
                        Some(value) => value,
                        None => self.cell(frame, code, cell)?,
                    };
                    frame.push(value);
                }
                Op::StoreName(name) => {
                    let value = frame.pop();
                    if let Some(space) = &frame.space {
                        let name = Value::Text(code.names[name as usize].clone());
                        self.set_item(space, name, value)?;
                        continue;
                    }
                    let names = frame.names.as_ref().unwrap_or(&frame.globals);
                    names
                        .borrow_mut()
                        .set_text(&code.names[name as usize], value);
                }
                Op::DeleteName(name) => {
                    let name = &code.names[name as usize];
                    let names = frame.names.as_ref().unwrap_or(&frame.globals);
                    let old = names.borrow_mut().remove_text(name);
                    if old.is_none() {
                        return Err(self.no_name(name));
                    }
                }
                Op::LoadAttribute(name) => {
                    let object = frame.pop();
                    let value = self.attribute(&object, &code.names[name as usize])?;
                    frame.push(value);
                }
                Op::StoreAttribute(name) => {
                    let object = frame.pop();
                    let value = frame.pop();
                    self.set_attribute(&object, &code.names[name as usize], value)?;
                }
                Op::DeleteAttribute(name) => {
                    let object = frame.pop();
                    self.delete_attribute(&object, &code.names[name as usize])?;
                }
                Op::LoadMethod(name) => {
                    let object = frame.pop();
                    let (function, own) = self.method(&object, &code.names[name as usize])?;
                    frame.push(function);
                    frame.push(own);
                }
                Op::GetItem => {
                    let key = frame.pop();
                    let object = frame.pop();
                    let value = match (&object, &key) {
                        (Value::List(list), Value::Int(place)) if *place >= 0 => {
                            list.0.borrow().get(*place as usize).cloned()
                        }
                        (Value::Tuple(list), Value::Int(place)) if *place >= 0 => {
                            list.get(*place as usize).cloned()
                        }
                        _ => None,
                    };
                    let value = match value {
                        Some(value) => value,
                        None => self.item(&object, &key)?,
                    };
                    frame.push(value);
                }
                Op::SetItem => {
                    let key = frame.pop();
                    let object = frame.pop();
                    let value = frame.pop();
                    self.set_item(&object, key, value)?;
                }
                Op::DeleteItem => {
                    let key = frame.pop();
                    let object = frame.pop();
                    self.delete_item(&object, &key)?;
                }
                Op::BuildSlice => {
                    let step = frame.pop();
                    let end = frame.pop();
                    let start = frame.pop();
                    frame.push(Value::Slice(Rc::new([start, end, step])));
                }
                Op::Unary(operation) => {
                    let value = frame.pop();
                    let value = self.unary(operation, &value)?;
                    frame.push(value);
                }
                Op::Binary(operation) => {
                    let right = frame.pop();
                    let left = frame.pop();
                    let value = match quick(operation, &left, &right) {
                        Some(value) => value,
                        None => self.binary(operation, &left, &right)?,
                    };
                    frame.push(value);
                }
                Op::Change(operation) => {
                    let right = frame.pop();
                    let left = frame.pop();
                    let value = match quick(operation, &left, &right) {
                        Some(value) => value,
                        None => self.change(operation, left, &right)?,
                    };
                    frame.push(value);
                }
                Op::Compare(how) => {
                    let right = frame.pop();
                    let left = frame.pop();
                    let value = match (&left, &right) {
                        (Value::Int(left), Value::Int(right)) => quick_compare(how, *left, *right),
                        _ => None,
                    };
                    let value = match value {
                        Some(value) => value,
                        None => self.compare(how, &left, &right)?,
                    };
                    frame.push(value);
                }
                Op::Jump(target) => {
                    if (target as usize) < frame.at {
                        self.look_for_stop()?;
                    }
                    frame.at = target as usize;
                }
                Op::JumpIfFalse(target) => {
                    let value = frame.pop();
                    if !self.truth(&value)? {
                        frame.at = target as usize;
                    }
                }
                Op::JumpIfTrue(target) => {
                    let value = frame.pop();
                    if self.truth(&value)? {
                        frame.at = target as usize;
                    }
                }
                Op::JumpIfFalseOrPop(target) => {
                    if self.truth(frame.top())? {
                        frame.pop();
                    } else {
                        frame.at = target as usize;
                    }
                }
                Op::JumpIfTrueOrPop(target) => {
                    if self.truth(frame.top())? {
                        frame.at = target as usize;
                    } else {
                        frame.pop();
                    }
                }
                Op::GetIterator => {
                    let value = frame.pop();
                    let iterator = self.iterate(&value)?;
                    frame.push(iterator);
                }
                Op::ForNext(target) => match self.next(frame.top())? {
                    Some(value) => frame.push(value),
                    None => {
                        frame.pop();
                        frame.at = target as usize;
                    }
                },
                Op::BuildTuple(count) => {
                    let values = frame.take(count as usize);
                    frame.push(Value::tuple(values));
                }
                Op::BuildList(count) => {
                    let values = frame.take(count as usize);
                    frame.push(Value::list(values));
                }
                Op::BuildSet(count) => {
                    let set = RefCell::new(Dict::new());
                    for value in frame.take(count as usize) {
                        self.put_in_set(&set, value)?;
                    }
                    frame.push(Value::set(set.into_inner(), false));
                }
                Op::BuildDict(count) => {
                    let dict = RefCell::new(Dict::new());
                    let mut values = frame.take(count as usize * 2).into_iter();
                    while let (Some(key), Some(value)) = (values.next(), values.next()) {
                        self.put(&dict, key, value)?;
                    }
                    frame.push(Value::Dict(Rc::new(dict)));
                }
                Op::BuildText(count) => {
                    let mut text = String::new();
                    for part in frame.take(count as usize) {
                        if let Value::Text(part) = &part {
                            text.push_str(part.as_str());
                        }
                    }
                    frame.push(text.into());
                }
                Op::AppendList(depth) => {
                    let value = frame.pop();
                    if let Value::List(list) = frame.below(depth as usize - 1) {
                        list.0.borrow_mut().push(value);
                    }
                }
                Op::AddSet(depth) => {
                    let value = frame.pop();
                    if let Value::Set(set) = frame.below(depth as usize - 1) {
                        self.put_in_set(&set.items, value)?;
                    }
                }
                Op::AddDict(depth) => {
                    let value = frame.pop();
                    let key = frame.pop();
                    if let Value::Dict(dict) = frame.below(depth as usize - 1) {
                        self.put(dict, key, value)?;
                    }
                }
                Op::ExtendList => {
                    let value = frame.pop();
                    if let Value::List(list) = frame.top() {
                        let values = self.collect(&value)?;
                        list.0.borrow_mut().extend(values);
                    }
                }
                Op::ExtendSet => {
                    let value = frame.pop();
                    if let Value::Set(set) = frame.top() {
                        for value in self.collect(&value)? {
                            self.put_in_set(&set.items, value)?;
                        }
                    }
                }
                Op::ExtendDict => {
                    let value = frame.pop();
                    if let Value::Dict(dict) = frame.top() {
                        self.merge(dict, &value)?;
                    }
                }
                Op::ExtendArguments => {
                    let value = frame.pop();
                    if let Value::List(list) = frame.top() {
                        let values = self.collect(&value).map_err(|error| {
                            if self.is_error(&error, "TypeError") && self.iterate(&value).is_err() {
                                let name = self.type_name(&value);
                                self.type_error(format!(
                                    "Value after * must be an iterable, not {name}"
                                ))
                            } else {
                                error
                            }
                        })?;
                        list.0.borrow_mut().extend(values);
                    }
                }
                Op::ExtendNamed => {
                    let value = frame.pop();
                    if let Value::Dict(dict) = frame.top() {
                        self.merge_named(dict, &value, frame.below(2))?;
                    }
                }
                Op::ListToTuple => {
                    if let Value::List(list) = frame.pop() {
                        let values = list.0.take();
                        frame.push(Value::tuple(values));
                    }
                }
                Op::Show(how) => {
                    let value = frame.pop();
                    let text = match how {
                        'r' => self.show(&value)?.into(),
                        'a' => super::show::only_ascii(&self.show(&value)?).into(),
                        _ if matches!(value, Value::Text(_)) => value,
                        's' => self.string(&value)?.into(),
                        _ => self.format(&value, "")?.into(),
                    };
                    frame.push(text);
                }
                Op::Format => {
                    let format = frame.pop();
                    let value = frame.pop();
                    if let Value::Text(format) = &format {
                        let text = self.format(&value, format.as_str())?;
                        frame.push(text.into());
                    }
                }
                Op::Unpack(count) => {
                    let value = frame.pop();
                    self.unpack(frame, &value, count as usize)?;
                }
                Op::UnpackStar(before, after) => {
                    let value = frame.pop();
                    self.unpack_star(frame, &value, before.into(), after.into())?;
                }
                Op::MakeFunction(place) => {
                    let named_defaults = frame.pop();
                    let defaults = frame.pop();
                    let (Value::Dict(named_defaults), Value::Tuple(defaults)) =
                        (named_defaults, defaults)
                    else {
                        continue;
                    };
                    let inner = code.codes[place as usize].clone();
                    let cells = inner
                        .free
                        .iter()
                        .map(|&cell| frame.cells[cell as usize].clone());
                    let cells = cells.collect();
                    frame.push(Value::Function(Rc::new(Function {
                        code: inner,
                        globals: frame.globals.clone(),
                        defaults: RefCell::new(defaults),
                        named_defaults,
                        cells,
                        fields: Dict::new().shared(),
                    })));
                }
                Op::MakeClass => {
                    let named = frame.pop();
                    let bases = frame.pop();
                    let name = frame.pop();
                    let body = frame.pop();
                    let class = self.build_class(&body, &name, bases, named)?;
                    frame.push(class);
                }
                Op::Call(count) => {
                    let value = self.call_top(frame, count as usize)?;
                    frame.push(value);
                }
                Op::CallMethod(count) => {
                    let place = frame.stack.len() - count as usize - 1;
                    let value = if frame.stack[place].is_missing() {
                        frame.stack.remove(place);
                        self.call_top(frame, count as usize)?
                    } else {
                        self.call_top(frame, count as usize + 1)?
                    };
                    frame.push(value);
                }
                Op::CallNamed(count, names) => {
                    let mut list = frame.take(count as usize);
                    let function = frame.pop();
                    let mut named = Vec::new();
                    if let Value::Tuple(names) = &code.constants[names as usize] {
                        let values = list.split_off(list.len() - names.len());
                        for (name, value) in names.iter().zip(values) {
                            if let Value::Text(name) = name {
                                named.push((name.clone(), value));
                            }
                        }
                    }
                    let value = self.call(&function, Given { list, named })?;
                    frame.push(value);
                }
                Op::CallStar => {
                    let named = frame.pop();
                    let list = frame.pop();
                    let function = frame.pop();
                    let given = Given {
                        list: self.collect(&list)?,
                        named: self.names_of(&named)?,
                    };
                    let value = self.call(&function, given)?;
                    frame.push(value);
                }
                Op::Return => return Ok(Exit::Return(frame.pop())),
                Op::Yield => return Ok(Exit::Yield(frame.pop())),
                Op::YieldFrom => {
                    let sent = frame.pop();
                    match self.pass_to(frame.top(), Ok(sent))? {
                        Step::Yielded(value) => {
                            frame.at -= 1;
                            return Ok(Exit::Yield(value));
                        }
                        Step::Returned(value) => {
                            frame.pop();
                            frame.push(value);
                        }
                    }
                }
                Op::Handle(target) | Op::HandleBelow(target) => {
                    let is_below = usize::from(matches!(op, Op::HandleBelow(_)));
                    frame.handlers.push(Handler {
                        target,
                        height: frame.stack.len() - is_below,
                        handled: self.handled.borrow().len() - handled,
                    });
                }
                Op::EndHandle => {
                    frame.handlers.pop();
                }
                Op::BeginError => self.handled.borrow_mut().push(frame.top().clone()),
                Op::EndError => {
                    let old = self.handled.borrow_mut().pop();
                    drop(old);
                }
                Op::IsError => {
                    let class = frame.pop();
                    let error = frame.pop();
                    let fits = self.fits_error(&error, &class)?;
                    frame.push(fits.into());
                }
                Op::Raise => {
                    let error = frame.pop();
                    return Err(self.to_error(error)?);
                }
                Op::RaiseFrom => {
                    let cause = frame.pop();
                    let error = frame.pop();
                    let error = self.to_error(error)?;
                    let cause = if cause.is_none() {
                        cause
                    } else {
                        self.to_error(cause)?
                    };
                    if let Value::Instance(instance) = &error {
                        instance.set_field(&self.names.cause, cause);
                        instance.set_field(&self.names.suppress, Value::Bool(true));
                    }
                    return Err(error);
                }
                Op::RaiseAgain => {
                    let error = self.handled.borrow().last().cloned();
                    return Err(match error {
                        Some(error) => error,
                        None => self.error("RuntimeError", "No active exception to reraise"),
                    });
                }
                Op::PassOn => return Err(frame.pop()),
                Op::AssertFailed => {
                    let message = frame.pop();
                    let arguments = if message.is_none() {
                        vec![]
                    } else {
                        vec![message]
                    };
                    return Err(self.error_with("AssertionError", arguments));
                }
                Op::EnterWith => {
                    let value = frame.pop();
                    let (exit, entered) = self.enter_with(&value)?;
                    frame.push(exit);
                    frame.push(entered);
                }
                Op::LeaveWith => {
                    let exit = frame.pop();
                    self.call_with(&exit, vec![Value::None, Value::None, Value::None])?;
                }
                Op::LeaveWithError => {
                    let error = frame.top().clone();
                    let exit = frame.below(1).clone();
                    let class = Value::Class(self.class_of(&error));
                    let answer = self.call_with(&exit, vec![class, error, Value::None])?;
                    let answer = self.truth(&answer)?;
                    frame.push(answer.into());
                }
                Op::Import(name) => {
                    let module = self.import(&code.names[name as usize], &frame.globals, false)?;
                    frame.push(module);
                }
                Op::ImportLast(name) => {
                    let module = self.import(&code.names[name as usize], &frame.globals, true)?;
                    frame.push(module);
                }
                Op::ImportFrom(name) => {
                    let value = self.import_from(frame.top(), &code.names[name as usize])?;
                    frame.push(value);
                }
                Op::ImportAll => {
                    let module = frame.pop();
                    self.import_all(&module, frame.names.as_ref().unwrap_or(&frame.globals))?;
                }
                Op::IsSequence(count, is_exact) => {
                    let value = frame.pop().plain();
                    let length = match &value {
                        Value::List(list) => Some(list.0.borrow().len()),
                        Value::Tuple(list) => Some(list.len()),
                        Value::Range(range) => Some(range.len() as usize),
                        _ => None,
                    };
                    let count = count as usize;
                    let fits = length.is_some_and(|length| {
                        if is_exact {
                            length == count
                        } else {
                            length >= count
                        }
                    });
                    frame.push(fits.into());
                }
                Op::HasKeys => {
                    let keys = frame.pop();
                    let object = frame.pop();
                    let values = self.values_of(&object, &keys)?;
                    frame.push(values);
                }
                Op::OtherKeys => {
                    let keys = frame.pop();
                    let rest = Dict::new().shared();
                    let object = frame.pop();
                    self.merge(&rest, &object)?;
                    for key in self.collect(&keys)? {
                        self.take_out(&rest, &key)?;
                    }
                    frame.push(Value::Dict(rest));
                }
                Op::FitsClass(positional, names) => {
                    let class = frame.pop();
                    let object = frame.pop();
                    let names = &code.constants[names as usize];
                    let parts = self.parts_of(&object, &class, positional as usize, names)?;
                    frame.push(parts);
                }
                Op::Globals => frame.push(Value::Dict(frame.globals.clone())),
                Op::Locals => {
                    let names = self.locals(frame, code);
                    frame.push(Value::Dict(names));
                }
                Op::Echo => {
                    let value = frame.pop();
                    if !value.is_none() {
                        let text = self.show(&value)?;
                        self.write(&format!("{text}\n"));
                        let name = self.text("_");
                        self.builtins.borrow_mut().set_text(&name, value);
                    }
                }
            }
        }
    }

    /// Adds arguments with names, which must not be there yet.
    fn merge_named(&self, all: &SharedDict, value: &Value, function: &Value) -> Outcome<()> {
        let more = RefCell::new(Dict::new());
        if !matches!(value.plain(), Value::Dict(_))
            && self.find_attribute(value, &self.names.keys)?.is_none()
        {
            let name = self.type_name(value);
            return Err(self.type_error(format!("Value after ** must be a mapping, not {name}")));
        }
        self.merge(&more, value)?;
        for (name, value) in more.borrow().iter() {
            let Value::Text(name) = name else {
                return Err(self.type_error("keywords must be strings"));
            };
            if all.borrow().find_text(name).is_some() {
                let name = name.as_str();
                let function = match function {
                    Value::Function(function) => function.code.full_name.as_str(),
                    Value::Class(class) => class.name.as_str(),
                    _ => "function",
                };
                let message =
                    format!("{function}() got multiple values for keyword argument '{name}'");
                return Err(self.type_error(message));
            }
            all.borrow_mut().set_text(name, value.clone());
        }
        Ok(())
    }

    fn locals(&self, frame: &Frame, code: &Code) -> SharedDict {
        if let Some(names) = &frame.names {
            return names.clone();
        }
        if code.locals.is_empty() && code.name.as_str() == "<module>" {
            return frame.globals.clone();
        }
        let mut names = Dict::new();
        for (name, value) in code.locals.iter().zip(&frame.stack) {
            if !value.is_missing() {
                names.set_text(name, value.clone());
            }
        }
        for (name, cell) in code.cells.iter().chain(&code.free_names).zip(&frame.cells) {
            let value = cell.borrow();
            if !value.is_missing() {
                names.set_text(name, value.clone());
            }
        }
        names.shared()
    }

    /// Calls what is below `count` arguments on the stack.
    fn call_top(&self, frame: &mut Frame, count: usize) -> Outcome {
        let place = frame.stack.len() - count;
        if let Value::Function(function) = &frame.stack[place - 1] {
            let function = function.clone();
            let code = &function.code;
            // Most calls have just the arguments that a function wants.
            let is_simple = count == code.positional
                && code.named_only == 0
                && !code.has_star
                && !code.has_double_star;
            if is_simple {
                let mut slots = Vec::with_capacity(code.slots() + 8);
                slots.extend(frame.stack.drain(place..));
                frame.pop();
                slots.resize_with(code.slots(), || Value::Missing);
                let new = self.frame(&function, slots, None);
                return self.start(&function, new);
            }
        }
        let list = frame.take(count);
        let function = frame.pop();
        self.call(&function, list.into())
    }

    fn unpack(&self, frame: &mut Frame, value: &Value, count: usize) -> Outcome<()> {
        match value {
            Value::Tuple(values) if values.len() == count => {
                frame.stack.extend(values.iter().rev().cloned());
                return Ok(());
            }
            Value::List(list) if list.0.borrow().len() == count => {
                frame.stack.extend(list.0.borrow().iter().rev().cloned());
                return Ok(());
            }
            _ => {}
        }
        let value_of = value;
        let iterator = self.iterate(value).map_err(|error| {
            if self.is_error(&error, "TypeError") {
                let name = self.type_name(value);
                return self.type_error(format!("cannot unpack non-iterable {name} object"));
            }
            error
        })?;
        let mut values = Vec::with_capacity(count);
        while let Some(value) = self.next(&iterator)? {
            if values.len() == count {
                // Python says how many there are if that is easy to know.
                let length = match value_of {
                    Value::List(_) | Value::Tuple(_) | Value::Dict(_) => {
                        Some(self.length(value_of)?)
                    }
                    _ => None,
                };
                let message = match length {
                    Some(got) => {
                        format!("too many values to unpack (expected {count}, got {got})")
                    }
                    None => format!("too many values to unpack (expected {count})"),
                };
                return Err(self.value_error(message));
            }
            values.push(value);
        }
        if values.len() < count {
            let got = values.len();
            let message = format!("not enough values to unpack (expected {count}, got {got})");
            return Err(self.value_error(message));
        }
        frame.stack.extend(values.into_iter().rev());
        Ok(())
    }

    fn unpack_star(
        &self,
        frame: &mut Frame,
        value: &Value,
        before: usize,
        after: usize,
    ) -> Outcome<()> {
        let mut values = self.collect(value)?;
        if values.len() < before + after {
            return Err(self.value_error(format!(
                "not enough values to unpack (expected at least {}, got {})",
                before + after,
                values.len()
            )));
        }
        let last = values.split_off(values.len() - after);
        let middle = values.split_off(before);
        frame.stack.extend(last.into_iter().rev());
        frame.push(Value::list(middle));
        frame.stack.extend(values.into_iter().rev());
        Ok(())
    }

    /// Whether an exception is of a class, or of one in a tuple.
    fn fits_error(&self, error: &Value, class: &Value) -> Outcome<bool> {
        match class {
            Value::Class(class) if class.comes_from(&self.types.base_exception) => {
                Ok(self.class_of(error).comes_from(class))
            }
            Value::Tuple(all) => {
                for class in &**all {
                    if self.fits_error(error, class)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => Err(self.type_error(
                "catching classes that do not inherit from BaseException is not allowed",
            )),
        }
    }

    /// Something that a program raises can also be a class.
    pub fn to_error(&self, value: Value) -> Outcome {
        let value = match &value {
            Value::Class(class) if class.comes_from(&self.types.base_exception) => {
                self.construct(class, Given::default())?
            }
            _ => value,
        };
        if !self.class_of(&value).comes_from(&self.types.base_exception) {
            return Err(self.type_error("exceptions must derive from BaseException"));
        }
        Ok(value)
    }

    fn enter_with(&self, value: &Value) -> Outcome<(Value, Value)> {
        let class = self.class_of(value);
        let find = |name: &Rc<Text>| match class.find(name) {
            Some(function) => self.bind(&function, value),
            None => {
                let name = name.as_str();
                let class = class.name.as_str();
                Err(self.type_error(format!(
                    "'{class}' object does not support the context manager protocol (missed {name} method)"
                )))
            }
        };
        let enter = find(&self.names.enter)?;
        let exit = find(&self.names.exit)?;
        let entered = self.call_with(&enter, Vec::new())?;
        Ok((exit, entered))
    }

    /// Lets a generator go on until it has something.
    pub fn resume(&self, generator: &Rc<Generator>, sent: Outcome) -> Outcome<Step> {
        if generator.is_running.get() {
            return Err(self.value_error("generator already executing"));
        }
        let Some(mut frame) = generator.frame.borrow_mut().take() else {
            sent?;
            return Ok(Step::Returned(Value::None));
        };
        let sent = if generator.has_started.replace(true) {
            // Something that goes wrong is for the inner one first.
            let waits = matches!(frame.code.ops.get(frame.at), Some(Op::YieldFrom));
            match sent {
                Err(error) if waits => {
                    generator.is_running.set(true);
                    let inner = frame.top().clone();
                    let result = self.deeper(|| self.pass_to(&inner, Err(error)));
                    generator.is_running.set(false);
                    match result {
                        Ok(Step::Yielded(value)) => {
                            *generator.frame.borrow_mut() = Some(frame);
                            return Ok(Step::Yielded(value));
                        }
                        Ok(Step::Returned(value)) => {
                            frame.pop();
                            frame.at += 1;
                            Some(Ok(value))
                        }
                        Err(error) => {
                            frame.at += 1;
                            Some(Err(error))
                        }
                    }
                }
                sent => Some(sent),
            }
        } else {
            match sent {
                Ok(value) if value.is_none() => None,
                Ok(_) => {
                    generator.has_started.set(false);
                    *generator.frame.borrow_mut() = Some(frame);
                    let message = "can't send non-None value to a just-started generator";
                    return Err(self.type_error(message));
                }
                Err(error) => {
                    frame.at = 1;
                    Some(Err(error))
                }
            }
        };
        generator.is_running.set(true);
        let result = self.deeper(|| self.run(&mut frame, sent));
        generator.is_running.set(false);
        match result {
            Ok(Exit::Yield(value)) => {
                *generator.frame.borrow_mut() = Some(frame);
                Ok(Step::Yielded(value))
            }
            Ok(Exit::Return(value)) => Ok(Step::Returned(value)),
            Err(error) if self.is_error(&error, "StopIteration") => {
                let new = self.error("RuntimeError", "generator raised StopIteration");
                if let Value::Instance(instance) = &new {
                    instance.set_field(&self.names.cause, error);
                }
                Err(new)
            }
            Err(error) => Err(error),
        }
    }

    /// For `yield from`: gives something to the inner iterator.
    fn pass_to(&self, inner: &Value, sent: Outcome) -> Outcome<Step> {
        if let Value::Generator(generator) = inner {
            return self.resume(generator, sent);
        }
        let sent = match sent {
            Ok(sent) => sent,
            Err(error) => {
                if let Some(throw) = self.find_attribute(inner, &self.text("throw"))? {
                    return self.call_with(&throw, vec![error]).map(Step::Yielded);
                }
                return Err(error);
            }
        };
        let result = if sent.is_none() {
            match self.next_or_stop(inner) {
                Ok(value) => return Ok(Step::Yielded(value)),
                Err(error) => error,
            }
        } else {
            match self.call_method(inner, "send", vec![sent]) {
                Ok(value) => return Ok(Step::Yielded(value)),
                Err(error) => error,
            }
        };
        if self.is_error(&result, "StopIteration") {
            return Ok(Step::Returned(self.stop_value(&result)));
        }
        Err(result)
    }

    /// What a generator returned.
    pub fn stop_value(&self, error: &Value) -> Value {
        if let Value::Instance(error) = error
            && let Some(Value::Tuple(arguments)) = error.field(&self.names.args)
            && let Some(first) = arguments.first()
        {
            return first.clone();
        }
        Value::None
    }

    /// The values of some keys as a tuple, or `None` if one of them is not there.
    fn values_of(&self, object: &Value, keys: &Value) -> Outcome {
        let Value::Dict(dict) = object.plain() else {
            return Ok(Value::None);
        };
        let mut values = Vec::new();
        for key in self.collect(keys)? {
            match self.look_up(&dict, &key)? {
                Some(value) => values.push(value),
                None => return Ok(Value::None),
            }
        }
        Ok(Value::tuple(values))
    }

    /// The parts of an object that a pattern wants, or `None` if it does not fit.
    fn parts_of(&self, object: &Value, class: &Value, positional: usize, names: &Value) -> Outcome {
        let Value::Class(wanted) = class else {
            return Err(self.type_error("called match pattern must be a class"));
        };
        if !self.is_instance(object, class)? {
            return Ok(Value::None);
        }
        let mut parts = Vec::new();
        if positional > 0 {
            let types = &self.types;
            let simple = [
                &types.int,
                &types.bool,
                &types.float,
                &types.text,
                &types.bytes,
                &types.list,
                &types.tuple,
                &types.dict,
                &types.set,
                &types.frozen_set,
            ];
            let fields = self.find_attribute(class, &self.names.match_args)?;
            if let Some(fields) = fields {
                let fields = self.collect(&fields)?;
                if fields.len() < positional {
                    let (name, count) = (wanted.name.as_str(), fields.len());
                    let plural = if count == 1 { "" } else { "s" };
                    return Err(self.type_error(format!(
                        "{name}() accepts {count} positional sub-pattern{plural} ({positional} given)"
                    )));
                }
                for field in &fields[..positional] {
                    let Value::Text(field) = field else {
                        return Err(self.type_error("__match_args__ elements must be strings"));
                    };
                    match self.find_or_none(object, field)? {
                        Some(value) => parts.push(value),
                        None => return Ok(Value::None),
                    }
                }
            } else if positional == 1 && simple.iter().any(|one| wanted.comes_from(one)) {
                parts.push(object.clone());
            } else {
                let name = wanted.name.as_str();
                return Err(self.type_error(format!(
                    "{name}() accepts 0 positional sub-patterns ({positional} given)"
                )));
            }
        }
        for name in self.collect(names)? {
            let Value::Text(name) = &name else {
                continue;
            };
            match self.find_or_none(object, name)? {
                Some(value) => parts.push(value),
                None => return Ok(Value::None),
            }
        }
        Ok(Value::tuple(parts))
    }

    /// Finds an attribute. It also counts as missing if code said so.
    pub fn find_or_none(&self, object: &Value, name: &Rc<Text>) -> Outcome<Option<Value>> {
        match self.find_attribute(object, name) {
            Err(error) if self.is_error(&error, "AttributeError") => Ok(None),
            other => other,
        }
    }
}

/// Numbers that need nothing special.
fn quick(operation: Binary, left: &Value, right: &Value) -> Option<Value> {
    match (left, right) {
        (Value::Int(left), Value::Int(right)) => {
            let (left, right) = (*left, *right);
            let result = match operation {
                Binary::Add => left.checked_add(right),
                Binary::Subtract => left.checked_sub(right),
                Binary::Multiply => left.checked_mul(right),
                Binary::And => Some(left & right),
                Binary::Or => Some(left | right),
                Binary::Xor => Some(left ^ right),
                Binary::FloorDivide if right > 0 => Some(left.div_euclid(right)),
                Binary::Modulo if right > 0 => Some(left.rem_euclid(right)),
                _ => return None,
            };
            Some(match result {
                Some(result) => Value::Int(result),
                None => {
                    let (left, right) = (i128::from(left), i128::from(right));
                    Big::from(match operation {
                        Binary::Add => left + right,
                        Binary::Subtract => left - right,
                        _ => left * right,
                    })
                    .into()
                }
            })
        }
        (Value::Float(left), Value::Float(right)) => Some(Value::Float(match operation {
            Binary::Add => left + right,
            Binary::Subtract => left - right,
            Binary::Multiply => left * right,
            Binary::Divide if *right != 0.0 => left / right,
            _ => return None,
        })),
        _ => None,
    }
}

fn quick_compare(how: Compare, left: i64, right: i64) -> Option<Value> {
    Some(Value::Bool(match how {
        Compare::Equal | Compare::Is => left == right,
        Compare::NotEqual | Compare::IsNot => left != right,
        Compare::Less => left < right,
        Compare::LessEqual => left <= right,
        Compare::Greater => left > right,
        Compare::GreaterEqual => left >= right,
        Compare::In | Compare::NotIn => return None,
    }))
}

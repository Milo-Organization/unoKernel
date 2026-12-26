//! The big loop: what every single step does.

use super::{Exit, Frame, Handler, Step};
use crate::reading::code::{Code, Op};
use crate::reading::tree::{Binary, Compare};
use crate::running::machine::Machine;
use crate::values::big::Big;
use crate::values::dict::Dict;
use crate::values::value::{Function, Given, Outcome, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

/// Numbers that need nothing special.
pub(super) fn quick(operation: Binary, left: &Value, right: &Value) -> Option<Value> {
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

pub(super) fn quick_compare(how: Compare, left: i64, right: i64) -> Option<Value> {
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

impl Machine {
    pub(super) fn steps(
        &self,
        frame: &mut Frame,
        code: &Rc<Code>,
        handled: usize,
    ) -> Outcome<Exit> {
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
                        'a' => crate::values::show::only_ascii(&self.show(&value)?).into(),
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
}

//! The methods of dictionaries.

use super::{Entry, add, add_for_class};
use crate::running::machine::Machine;
use crate::values::dict::{Dict, SharedDict};
use crate::values::value::{Class, Given, Outcome, Takes, Value, View, ViewKind};
use alloc::rc::Rc;
use alloc::vec;

fn fill(machine: &Machine, dict: &SharedDict, given: Given) -> Outcome<()> {
    let named = given.named;
    let given = Given::from(given.list);
    let [value] = given.fixed(machine, "dict", ["iterable"], 0)?;
    if !value.is_missing() {
        machine.merge(dict, &value)?;
    }
    for (name, value) in named {
        dict.borrow_mut().set_text(&name, value);
    }
    Ok(())
}

pub fn make(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    let dict = Dict::new().shared();
    fill(machine, &dict, given)?;
    Ok(machine.wrap(class, Value::Dict(dict)))
}

fn this(machine: &Machine, given: &mut Given) -> Outcome<SharedDict> {
    match given.this() {
        Value::Dict(dict) => Ok(dict),
        other => Err(super::wrong_object(machine, "dict", &other)),
    }
}

fn view(machine: &Machine, mut given: Given, kind: ViewKind) -> Outcome {
    let dict = this(machine, &mut given)?;
    Ok(Value::View(Rc::new(View { dict, kind })))
}

const METHODS: &[Entry] = &[
    ("__init__", |m, mut g| {
        fill(m, &this(m, &mut g)?, g)?;
        Ok(Value::None)
    }),
    ("keys", |m, g| view(m, g, ViewKind::Keys)),
    ("values", |m, g| view(m, g, ViewKind::Values)),
    ("items", |m, g| view(m, g, ViewKind::Items)),
    ("get", |m, mut g| {
        let dict = this(m, &mut g)?;
        let [key, default] = g.fixed(m, "get", ["key", "default"], 1)?;
        Ok(m.look_up(&dict, &key)?.unwrap_or(default.or_none()))
    }),
    ("setdefault", |m, mut g| {
        let dict = this(m, &mut g)?;
        let [key, default] = g.fixed(m, "setdefault", ["key", "default"], 1)?;
        if let Some(value) = m.look_up(&dict, &key)? {
            return Ok(value);
        }
        let default = default.or_none();
        m.put(&dict, key, default.clone())?;
        Ok(default)
    }),
    ("pop", |m, mut g| {
        let dict = this(m, &mut g)?;
        let [key, default] = g.fixed(m, "pop", ["key", "default"], 1)?;
        match m.take_out(&dict, &key)? {
            Some(value) => Ok(value),
            None if default.is_missing() => Err(m.error_with("KeyError", vec![key])),
            None => Ok(default),
        }
    }),
    ("popitem", |m, mut g| {
        let dict = this(m, &mut g)?;
        let last = dict.borrow().last();
        match last.and_then(|place| dict.borrow_mut().remove(place)) {
            Some((key, value)) => Ok(Value::tuple(vec![key, value])),
            None => Err(m.error("KeyError", "popitem(): dictionary is empty")),
        }
    }),
    ("update", |m, mut g| {
        fill(m, &this(m, &mut g)?, g)?;
        Ok(Value::None)
    }),
    ("clear", |m, mut g| {
        let old = this(m, &mut g)?.take();
        drop(old);
        Ok(Value::None)
    }),
    ("copy", |m, mut g| {
        Ok(Value::dict(this(m, &mut g)?.borrow().copied()))
    }),
];

pub fn prepare(machine: &Machine) {
    let class = &machine.types.dict;
    add(machine, class, Takes::Inner, METHODS);
    add_for_class(
        machine,
        class,
        &[("fromkeys", |machine, mut given| {
            let class = given.this();
            let [keys, value] = given.fixed(machine, "fromkeys", ["iterable", "value"], 1)?;
            let result = machine.call_with(&class, vec![])?;
            let value = value.or_none();
            machine.each(&keys, |key| {
                machine.set_item(&result, key, value.clone())?;
                Ok(true)
            })?;
            Ok(result)
        })],
    );
}

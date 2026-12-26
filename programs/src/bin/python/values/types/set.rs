//! Sets, also those that never change.

use super::{Entry, add};
use crate::reading::tree::Binary;
use crate::running::machine::Machine;
use crate::values::dict::Dict;
use crate::values::value::{Class, Given, Outcome, Set, Takes, Value};
use alloc::rc::Rc;
use alloc::vec;
use core::cell::RefCell;

fn filled(machine: &Machine, given: Given, name: &str) -> Outcome<Dict> {
    let [value] = given.fixed(machine, name, ["iterable"], 0)?;
    if value.is_missing() {
        return Ok(Dict::new());
    }
    Ok(machine.to_set(&value)?.into_inner())
}

pub fn make(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    let items = filled(machine, given, "set")?;
    Ok(machine.wrap(class, Value::set(items, false)))
}

pub fn make_frozen(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    if let [value @ Value::Set(set)] = &given.list[..]
        && set.is_frozen
        && class.is_built_in
    {
        return Ok(value.clone());
    }
    let items = filled(machine, given, "frozenset")?;
    Ok(machine.wrap(class, Value::set(items, true)))
}

fn this(machine: &Machine, given: &mut Given) -> Outcome<Rc<Set>> {
    match given.this() {
        Value::Set(set) => Ok(set),
        other => Err(super::wrong_object(machine, "set", &other)),
    }
}

/// Does the same with every argument, and returns a new set.
fn combined(machine: &Machine, set: &Set, given: Given, operation: Binary) -> Outcome<Dict> {
    let mut result = RefCell::new(set.items.borrow().copied());
    for other in &given.list {
        let other = machine.to_set(other)?;
        result = RefCell::new(machine.combine(operation, &result, &other)?);
    }
    Ok(result.into_inner())
}

fn new(machine: &Machine, mut given: Given, operation: Binary) -> Outcome {
    let set = this(machine, &mut given)?;
    let items = combined(machine, &set, given, operation)?;
    Ok(Value::set(items, set.is_frozen))
}

fn change(machine: &Machine, mut given: Given, operation: Binary) -> Outcome {
    let set = this(machine, &mut given)?;
    let items = combined(machine, &set, given, operation)?;
    let old = set.items.replace(items);
    drop(old);
    Ok(Value::None)
}

fn with_other(
    machine: &Machine,
    mut given: Given,
    action: fn(&Machine, &RefCell<Dict>, &RefCell<Dict>) -> Outcome<bool>,
) -> Outcome {
    let set = this(machine, &mut given)?;
    let [other] = given.fixed(machine, "method", ["other"], 1)?;
    let other = machine.to_set(&other)?;
    Ok(action(machine, &set.items, &other)?.into())
}

const METHODS: &[Entry] = &[
    ("union", |m, g| new(m, g, Binary::Or)),
    ("intersection", |m, g| new(m, g, Binary::And)),
    ("difference", |m, g| new(m, g, Binary::Subtract)),
    ("symmetric_difference", |m, g| new(m, g, Binary::Xor)),
    ("issubset", |m, g| {
        with_other(m, g, |m, own, other| m.is_part(own, other))
    }),
    ("issuperset", |m, g| {
        with_other(m, g, |m, own, other| m.is_part(other, own))
    }),
    ("isdisjoint", |m, g| {
        with_other(m, g, |m, own, other| {
            Ok(m.combine(Binary::And, own, other)?.is_empty())
        })
    }),
    ("copy", |m, mut g| {
        let set = this(m, &mut g)?;
        Ok(Value::set(set.items.borrow().copied(), set.is_frozen))
    }),
];

const CHANGING: &[Entry] = &[
    ("__init__", |m, mut g| {
        let set = this(m, &mut g)?;
        let items = filled(m, g, "set")?;
        let old = set.items.replace(items);
        drop(old);
        Ok(Value::None)
    }),
    ("add", |m, mut g| {
        let set = this(m, &mut g)?;
        let [value] = g.fixed(m, "set.add", ["object"], 1)?;
        m.put_in_set(&set.items, value)?;
        Ok(Value::None)
    }),
    ("remove", |m, mut g| {
        let set = this(m, &mut g)?;
        let [value] = g.fixed(m, "set.remove", ["object"], 1)?;
        match m.take_out(&set.items, &value)? {
            Some(_) => Ok(Value::None),
            None => Err(m.error_with("KeyError", vec![value])),
        }
    }),
    ("discard", |m, mut g| {
        let set = this(m, &mut g)?;
        let [value] = g.fixed(m, "set.discard", ["object"], 1)?;
        m.take_out(&set.items, &value)?;
        Ok(Value::None)
    }),
    ("pop", |m, mut g| {
        let set = this(m, &mut g)?;
        let first = set.items.borrow().first();
        match first.and_then(|place| set.items.borrow_mut().remove(place)) {
            Some((key, _)) => Ok(key),
            None => Err(m.error("KeyError", "pop from an empty set")),
        }
    }),
    ("clear", |m, mut g| {
        let old = this(m, &mut g)?.items.take();
        drop(old);
        Ok(Value::None)
    }),
    ("update", |m, g| change(m, g, Binary::Or)),
    ("intersection_update", |m, g| change(m, g, Binary::And)),
    ("difference_update", |m, g| change(m, g, Binary::Subtract)),
    ("symmetric_difference_update", |m, g| {
        change(m, g, Binary::Xor)
    }),
];

pub fn prepare(machine: &Machine) {
    let types = &machine.types;
    add(machine, &types.set, Takes::Inner, METHODS);
    add(machine, &types.set, Takes::Inner, CHANGING);
    add(machine, &types.frozen_set, Takes::Inner, METHODS);
}

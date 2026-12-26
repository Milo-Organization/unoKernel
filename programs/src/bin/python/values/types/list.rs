//! Lists and tuples.

use super::{Entry, add};
use crate::running::machine::Machine;
use crate::values::value::{Class, Given, List, Outcome, Takes, Value};
use alloc::rc::Rc;
use alloc::vec::Vec;

fn items(machine: &Machine, given: Given, name: &str) -> Outcome<Vec<Value>> {
    given.no_names(machine, name)?;
    let [value] = given.fixed(machine, name, ["iterable"], 0)?;
    if value.is_missing() {
        Ok(Vec::new())
    } else {
        machine.collect(&value)
    }
}

pub fn make(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    let items = items(machine, given, "list")?;
    Ok(machine.wrap(class, Value::list(items)))
}

pub fn make_tuple(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    if let [value @ Value::Tuple(_)] = &given.list[..]
        && class.is_built_in
    {
        return Ok(value.clone());
    }
    let items = items(machine, given, "tuple")?;
    Ok(machine.wrap(class, Value::tuple(items)))
}

fn this(machine: &Machine, given: &mut Given) -> Outcome<Rc<List>> {
    match given.this() {
        Value::List(list) => Ok(list),
        other => Err(super::wrong_object(machine, "list", &other)),
    }
}

/// Where a value is.
fn position(machine: &Machine, all: &[Value], given: Given, kind: &str) -> Outcome {
    let [value, start, end] = given.fixed(machine, "index", ["value", "start", "stop"], 1)?;
    let slice = [start.or_none(), end.or_none(), Value::None];
    let part = machine.part(&slice, all.len())?;
    let start = part.start as usize;
    for (place, one) in all.iter().enumerate().skip(start).take(part.count) {
        if machine.same_or_equal(one, &value)? {
            return Ok(place.into());
        }
    }
    Err(machine.value_error(alloc::format!("{kind}.index(x): x not in {kind}")))
}

fn count(machine: &Machine, all: &[Value], given: Given) -> Outcome {
    let [value] = given.fixed(machine, "count", ["value"], 1)?;
    let mut count = 0usize;
    for one in all {
        count += usize::from(machine.same_or_equal(one, &value)?);
    }
    Ok(count.into())
}

const METHODS: &[Entry] = &[
    ("__init__", |m, mut g| {
        let list = this(m, &mut g)?;
        let new = items(m, g, "list")?;
        let old = list.0.replace(new);
        drop(old);
        Ok(Value::None)
    }),
    ("append", |m, mut g| {
        let list = this(m, &mut g)?;
        let [value] = g.fixed(m, "list.append", ["object"], 1)?;
        list.0.borrow_mut().push(value);
        Ok(Value::None)
    }),
    ("extend", |m, mut g| {
        let list = this(m, &mut g)?;
        let [values] = g.fixed(m, "list.extend", ["iterable"], 1)?;
        let values = m.collect(&values)?;
        list.0.borrow_mut().extend(values);
        Ok(Value::None)
    }),
    ("insert", |m, mut g| {
        let list = this(m, &mut g)?;
        let [place, value] = g.fixed(m, "insert", ["index", "object"], 2)?;
        let place = m.index(&place)?;
        let mut list = list.0.borrow_mut();
        let length = list.len() as i64;
        let place = if place < 0 { place + length } else { place };
        list.insert(place.clamp(0, length) as usize, value);
        Ok(Value::None)
    }),
    ("remove", |m, mut g| {
        let list = this(m, &mut g)?;
        let [value] = g.fixed(m, "list.remove", ["value"], 1)?;
        let mut place = 0;
        loop {
            let Some(one) = list.0.borrow().get(place).cloned() else {
                return Err(m.value_error("list.remove(x): x not in list"));
            };
            if m.same_or_equal(&one, &value)? {
                break;
            }
            place += 1;
        }
        let mut list = list.0.borrow_mut();
        let old = (place < list.len()).then(|| list.remove(place));
        drop(list);
        drop(old);
        Ok(Value::None)
    }),
    ("pop", |m, mut g| {
        let list = this(m, &mut g)?;
        let [place] = g.fixed(m, "pop", ["index"], 0)?;
        let mut list = list.0.borrow_mut();
        let length = list.len() as i64;
        if length == 0 {
            return Err(m.error("IndexError", "pop from empty list"));
        }
        let place = if place.is_missing() {
            -1
        } else {
            m.index(&place)?
        };
        let place = if place < 0 { place + length } else { place };
        if !(0..length).contains(&place) {
            return Err(m.error("IndexError", "pop index out of range"));
        }
        Ok(list.remove(place as usize))
    }),
    ("clear", |m, mut g| {
        let old = this(m, &mut g)?.0.take();
        drop(old);
        Ok(Value::None)
    }),
    ("copy", |m, mut g| {
        Ok(Value::list(this(m, &mut g)?.0.borrow().clone()))
    }),
    ("reverse", |m, mut g| {
        this(m, &mut g)?.0.borrow_mut().reverse();
        Ok(Value::None)
    }),
    ("index", |m, mut g| {
        let list = this(m, &mut g)?.0.borrow().clone();
        position(m, &list, g, "list")
    }),
    ("count", |m, mut g| {
        let list = this(m, &mut g)?.0.borrow().clone();
        count(m, &list, g)
    }),
    ("sort", |m, mut g| {
        let list = this(m, &mut g)?;
        let key = g.named("key").unwrap_or(Value::None);
        let is_reversed = g.named("reverse").unwrap_or(Value::None);
        g.no_names(m, "sort")?;
        g.fixed::<0>(m, "sort", [], 0)?;
        let items = list.0.take();
        // If something goes wrong, the list keeps what it had.
        let result = m.sort(items.clone(), &key, m.truth(&is_reversed)?);
        *list.0.borrow_mut() = match &result {
            Ok(sorted) => sorted.clone(),
            Err(_) => items,
        };
        result.map(|_| Value::None)
    }),
];

const TUPLE_METHODS: &[Entry] = &[
    ("index", |m, mut g| {
        let all = m.collect(&g.this())?;
        position(m, &all, g, "tuple")
    }),
    ("count", |m, mut g| {
        let all = m.collect(&g.this())?;
        count(m, &all, g)
    }),
];

pub fn prepare(machine: &Machine) {
    add(machine, &machine.types.list, Takes::Inner, METHODS);
    add(machine, &machine.types.tuple, Takes::Inner, TUPLE_METHODS);
    add(machine, &machine.types.range, Takes::Inner, TUPLE_METHODS);
}

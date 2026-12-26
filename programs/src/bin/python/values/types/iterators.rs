//! Things that give one value after the other: `range`, `zip`, generators and others.

use super::{Entry, add};
use crate::running::machine::Machine;
use crate::running::run::Step;
use crate::values::value::{Class, Generator, Given, Outcome, Range, Takes, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

fn at_least_one(machine: &Machine, given: &Given, name: &str) -> Outcome<()> {
    if given.list.is_empty() {
        let message = format!("{name} expected at least 1 argument, got 0");
        return Err(machine.type_error(message));
    }
    Ok(())
}

pub fn make_range(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    at_least_one(machine, &given, "range")?;
    let [first, second, step] = given.fixed(machine, "range", ["start", "stop", "step"], 1)?;
    let first = machine.index(&first)?;
    let (start, end) = if second.is_missing() {
        (0, first)
    } else {
        (first, machine.index(&second)?)
    };
    let step = if step.is_missing() {
        1
    } else {
        machine.index(&step)?
    };
    if step == 0 {
        return Err(machine.value_error("range() arg 3 must not be zero"));
    }
    Ok(Value::Range(Rc::new(Range { start, end, step })))
}

pub fn make_slice(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    at_least_one(machine, &given, "slice")?;
    let [first, second, step] = given.fixed(machine, "slice", ["start", "stop", "step"], 1)?;
    let (start, end) = if second.is_missing() {
        (Value::None, first)
    } else {
        (first, second)
    };
    Ok(Value::Slice(Rc::new([start, end, step.or_none()])))
}

pub fn make_enumerate(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    if given.list.is_empty() && given.named.is_empty() {
        let message = "enumerate() missing required argument 'iterable'";
        return Err(machine.type_error(message));
    }
    let [items, start] = given.fixed(machine, "enumerate", ["iterable", "start"], 1)?;
    let mut number = if start.is_missing() {
        0
    } else {
        machine.index(&start)?
    };
    let iterator = machine.iterate(&items)?;
    Ok(Value::steps("enumerate", move |machine| {
        Ok(machine.next(&iterator)?.map(|value| {
            number += 1;
            Value::tuple(vec![Value::Int(number - 1), value])
        }))
    }))
}

/// One value of each iterator, or nothing if one of them has ended. If all have to be as
/// long as each other, that is an error.
fn one_of_each(
    machine: &Machine,
    iterators: &[Value],
    is_strict: bool,
    name: &str,
) -> Outcome<Option<Vec<Value>>> {
    let mut values = Vec::with_capacity(iterators.len());
    for (place, iterator) in iterators.iter().enumerate() {
        match machine.next(iterator)? {
            Some(value) => values.push(value),
            None if is_strict && place > 0 => {
                let others = if place == 1 {
                    " 1".into()
                } else {
                    format!("s 1-{place}")
                };
                let number = place + 1;
                return Err(machine.value_error(format!(
                    "{name}() argument {number} is shorter than argument{others}"
                )));
            }
            None => {
                if is_strict {
                    for (place, other) in iterators.iter().enumerate().skip(1) {
                        if machine.next(other)?.is_some() {
                            let others = if place == 1 {
                                " 1".into()
                            } else {
                                format!("s 1-{place}")
                            };
                            let number = place + 1;
                            return Err(machine.value_error(format!(
                                "{name}() argument {number} is longer than argument{others}"
                            )));
                        }
                    }
                }
                return Ok(None);
            }
        }
    }
    Ok(Some(values))
}

fn iterators(machine: &Machine, values: &[Value]) -> Outcome<Vec<Value>> {
    values.iter().map(|value| machine.iterate(value)).collect()
}

pub fn make_zip(machine: &Machine, _: &Rc<Class>, mut given: Given) -> Outcome {
    let is_strict = machine.truth(&given.named("strict").unwrap_or(Value::None))?;
    given.no_names(machine, "zip")?;
    let iterators = iterators(machine, &given.list)?;
    Ok(Value::steps("zip", move |machine| {
        if iterators.is_empty() {
            return Ok(None);
        }
        Ok(one_of_each(machine, &iterators, is_strict, "zip")?.map(Value::tuple))
    }))
}

pub fn make_map(machine: &Machine, _: &Rc<Class>, mut given: Given) -> Outcome {
    let is_strict = machine.truth(&given.named("strict").unwrap_or(Value::None))?;
    given.no_names(machine, "map")?;
    if given.list.len() < 2 {
        return Err(machine.type_error("map() must have at least two arguments."));
    }
    let function = given.this();
    let iterators = iterators(machine, &given.list)?;
    Ok(Value::steps("map", move |machine| {
        match one_of_each(machine, &iterators, is_strict, "map")? {
            Some(values) => machine.call_with(&function, values).map(Some),
            None => Ok(None),
        }
    }))
}

pub fn make_filter(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    let [function, items] = given.fixed(machine, "filter", ["function", "iterable"], 2)?;
    let iterator = machine.iterate(&items)?;
    Ok(Value::steps("filter", move |machine| {
        while let Some(value) = machine.next(&iterator)? {
            let answer = if function.is_none() {
                value.clone()
            } else {
                machine.call_with(&function, vec![value.clone()])?
            };
            if machine.truth(&answer)? {
                return Ok(Some(value));
            }
        }
        Ok(None)
    }))
}

pub fn make_reversed(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    let [value] = given.fixed(machine, "reversed", ["object"], 1)?;
    machine.reversed(&value)
}

impl Machine {
    pub fn reversed(&self, value: &Value) -> Outcome {
        if let Some(result) = self.call_own(value, &self.names.reversed, vec![])? {
            return Ok(result);
        }
        let all = match value.plain() {
            Value::Dict(_) | Value::View(_) => Value::list(self.collect(&value.plain())?),
            plain @ (Value::List(_)
            | Value::Tuple(_)
            | Value::Text(_)
            | Value::Range(_)
            | Value::Bytes(_)) => plain,
            _ if self.own_method(value, &self.names.get_item).is_some()
                && self.own_method(value, &self.names.len).is_some() =>
            {
                value.clone()
            }
            _ => {
                let name = self.type_name(value);
                return Err(self.type_error(format!("'{name}' object is not reversible")));
            }
        };
        let mut left = self.length(&all)?;
        Ok(Value::steps("reversed", move |machine| {
            if left == 0 {
                return Ok(None);
            }
            left -= 1;
            machine.item(&all, &left.into()).map(Some)
        }))
    }
}

fn generator(machine: &Machine, given: &mut Given) -> Outcome<Rc<Generator>> {
    match given.this() {
        Value::Generator(generator) => Ok(generator),
        other => Err(super::wrong_object(machine, "generator", &other)),
    }
}

/// Lets a generator go on, and raises an exception if it ends.
fn go_on(machine: &Machine, generator: &Rc<Generator>, sent: Outcome) -> Outcome {
    match machine.resume(generator, sent)? {
        Step::Yielded(value) => Ok(value),
        Step::Returned(value) => {
            let arguments = if value.is_none() { vec![] } else { vec![value] };
            Err(machine.error_with("StopIteration", arguments))
        }
    }
}

const GENERATOR: &[Entry] = &[
    ("send", |m, mut g| {
        let generator = generator(m, &mut g)?;
        let [value] = g.fixed(m, "generator.send", ["value"], 1)?;
        go_on(m, &generator, Ok(value))
    }),
    ("throw", |m, mut g| {
        let generator = generator(m, &mut g)?;
        let [class, value, _] = g.fixed(m, "throw", ["type", "value", "traceback"], 1)?;
        let error = if value.is_missing() || value.is_none() {
            class
        } else {
            value
        };
        go_on(m, &generator, Err(m.to_error(error)?))
    }),
    ("close", |m, mut g| {
        let generator = generator(m, &mut g)?;
        if !generator.has_started.get() {
            generator.frame.take();
            return Ok(Value::None);
        }
        let error = m.error_with("GeneratorExit", vec![]);
        match m.resume(&generator, Err(error)) {
            Ok(Step::Yielded(_)) => Err(m.error("RuntimeError", "generator ignored GeneratorExit")),
            Ok(Step::Returned(value)) => Ok(value),
            Err(error) if m.is_error(&error, "GeneratorExit") => Ok(Value::None),
            Err(error) => Err(error),
        }
    }),
];

const ITERATOR: &[Entry] = &[
    ("__iter__", |_, mut g| Ok(g.this())),
    ("__next__", |m, mut g| m.next_or_stop(&g.this())),
];

pub fn prepare(machine: &Machine) {
    let types = &machine.types;
    let all = [
        &types.iterator,
        &types.enumerate,
        &types.zip,
        &types.map,
        &types.filter,
        &types.reversed,
        &types.generator,
    ];
    for class in all {
        add(machine, class, Takes::Object, ITERATOR);
    }
    add(machine, &types.generator, Takes::Object, GENERATOR);
    add(
        machine,
        &types.slice,
        Takes::Object,
        &[("indices", |m, mut g| {
            let this = g.this();
            let [length] = g.fixed(m, "slice.indices", ["length"], 1)?;
            let length = m.index(&length)?.max(0) as usize;
            let Value::Slice(slice) = &this else {
                return Err(super::wrong_object(m, "slice", &this));
            };
            let part = m.part(slice, length)?;
            // Python tells the limits, not how many there are.
            let is_back = part.step < 0;
            let end = match &slice[1] {
                Value::None if is_back => -1,
                Value::None => length as i64,
                end => {
                    let end = m.index(end)?;
                    let end = if end < 0 { end + length as i64 } else { end };
                    let (low, high) = if is_back {
                        (-1, length as i64 - 1)
                    } else {
                        (0, length as i64)
                    };
                    end.clamp(low, high)
                }
            };
            Ok(Value::tuple(vec![
                part.start.into(),
                end.into(),
                part.step.into(),
            ]))
        })],
    );
}

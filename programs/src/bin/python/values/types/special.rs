//! The methods with `__` around their names. Operators do not need them, but programs
//! can call them, or look whether they are there.

use super::{Entry, add};
use crate::reading::tree::{Binary, Compare, Unary};
use crate::running::machine::Machine;
use crate::values::value::{Class, Given, Outcome, Takes, Value};
use alloc::rc::Rc;

fn two(mut given: Given, machine: &Machine) -> Outcome<(Value, Value)> {
    let this = given.this();
    let [other] = given.fixed(machine, "method", ["other"], 1)?;
    Ok((this, other))
}

fn binary(machine: &Machine, given: Given, operation: Binary) -> Outcome {
    let (left, right) = two(given, machine)?;
    let result = machine.plain_binary(operation, &left, &right.plain())?;
    Ok(result.unwrap_or(Value::NotImplemented))
}

fn reversed(machine: &Machine, given: Given, operation: Binary) -> Outcome {
    let (left, right) = two(given, machine)?;
    let result = machine.plain_binary(operation, &right.plain(), &left)?;
    Ok(result.unwrap_or(Value::NotImplemented))
}

fn change(machine: &Machine, given: Given, operation: Binary) -> Outcome {
    let (left, right) = two(given, machine)?;
    machine.change(operation, left, &right)
}

fn compare(machine: &Machine, given: Given, how: Compare) -> Outcome {
    let (left, right) = two(given, machine)?;
    let right = right.plain();
    let is_equality = matches!(how, Compare::Equal | Compare::NotEqual);
    let fits = match (&left, &right) {
        (left, right) if left.number().is_some() => right.number().is_some(),
        (Value::Set(_) | Value::View(_), Value::Set(_) | Value::View(_)) => true,
        (left, right) => Rc::ptr_eq(&machine.class_of(left), &machine.class_of(right)),
    };
    if !fits {
        return Ok(Value::NotImplemented);
    }
    match machine.compare(how, &left, &right) {
        Err(error) if !is_equality && machine.is_error(&error, "TypeError") => {
            Ok(Value::NotImplemented)
        }
        result => result,
    }
}

const EQUALITY: &[Entry] = &[
    ("__eq__", |m, g| compare(m, g, Compare::Equal)),
    ("__ne__", |m, g| compare(m, g, Compare::NotEqual)),
    ("__hash__", |m, mut g| {
        Ok(Value::Int(m.hash(&g.this())? as i64))
    }),
];

const ORDER: &[Entry] = &[
    ("__lt__", |m, g| compare(m, g, Compare::Less)),
    ("__le__", |m, g| compare(m, g, Compare::LessEqual)),
    ("__gt__", |m, g| compare(m, g, Compare::Greater)),
    ("__ge__", |m, g| compare(m, g, Compare::GreaterEqual)),
];

const NUMBER: &[Entry] = &[
    ("__add__", |m, g| binary(m, g, Binary::Add)),
    ("__radd__", |m, g| reversed(m, g, Binary::Add)),
    ("__sub__", |m, g| binary(m, g, Binary::Subtract)),
    ("__rsub__", |m, g| reversed(m, g, Binary::Subtract)),
    ("__mul__", |m, g| binary(m, g, Binary::Multiply)),
    ("__rmul__", |m, g| reversed(m, g, Binary::Multiply)),
    ("__truediv__", |m, g| binary(m, g, Binary::Divide)),
    ("__rtruediv__", |m, g| reversed(m, g, Binary::Divide)),
    ("__floordiv__", |m, g| binary(m, g, Binary::FloorDivide)),
    ("__rfloordiv__", |m, g| reversed(m, g, Binary::FloorDivide)),
    ("__mod__", |m, g| binary(m, g, Binary::Modulo)),
    ("__rmod__", |m, g| reversed(m, g, Binary::Modulo)),
    ("__pow__", |m, g| binary(m, g, Binary::Power)),
    ("__rpow__", |m, g| reversed(m, g, Binary::Power)),
    ("__neg__", |m, mut g| m.unary(Unary::Minus, &g.this())),
    ("__pos__", |m, mut g| m.unary(Unary::Plus, &g.this())),
    ("__abs__", |m, mut g| m.absolute(&g.this())),
    ("__bool__", |m, mut g| Ok(m.truth(&g.this())?.into())),
    ("__int__", |m, mut g| m.to_whole(&g.this())),
    ("__trunc__", |m, mut g| m.to_whole(&g.this())),
    ("__float__", |m, mut g| Ok(m.float(&g.this())?.into())),
    ("__round__", |m, mut g| {
        let this = g.this();
        let [digits] = g.fixed(m, "__round__", ["ndigits"], 0)?;
        m.round(&this, &digits.or_none())
    }),
    ("__divmod__", |m, g| {
        let (left, right) = two(g, m)?;
        m.divide_both(&left, &right)
    }),
];

const BITS: &[Entry] = &[
    ("__and__", |m, g| binary(m, g, Binary::And)),
    ("__rand__", |m, g| reversed(m, g, Binary::And)),
    ("__or__", |m, g| binary(m, g, Binary::Or)),
    ("__ror__", |m, g| reversed(m, g, Binary::Or)),
    ("__xor__", |m, g| binary(m, g, Binary::Xor)),
    ("__rxor__", |m, g| reversed(m, g, Binary::Xor)),
];

const WHOLE: &[Entry] = &[
    ("__lshift__", |m, g| binary(m, g, Binary::ShiftLeft)),
    ("__rshift__", |m, g| binary(m, g, Binary::ShiftRight)),
    ("__invert__", |m, mut g| m.unary(Unary::Invert, &g.this())),
    ("__index__", |m, mut g| m.integer(&g.this())),
];

const ITERABLE: &[Entry] = &[("__iter__", |m, mut g| m.iterate(&g.this()))];

const COLLECTION: &[Entry] = &[
    ("__len__", |m, mut g| Ok(m.length(&g.this())?.into())),
    ("__contains__", |m, g| {
        let (all, one) = two(g, m)?;
        Ok(m.contains(&all, &one)?.into())
    }),
];

const ITEMS: &[Entry] = &[("__getitem__", |m, g| {
    let (object, key) = two(g, m)?;
    m.item(&object, &key)
})];

const CHANGE_ITEMS: &[Entry] = &[
    ("__setitem__", |m, mut g| {
        let this = g.this();
        let [key, value] = g.fixed(m, "__setitem__", ["key", "value"], 2)?;
        m.set_item(&this, key, value)?;
        Ok(Value::None)
    }),
    ("__delitem__", |m, g| {
        let (object, key) = two(g, m)?;
        m.delete_item(&object, &key)?;
        Ok(Value::None)
    }),
];

const JOIN: &[Entry] = &[
    ("__add__", |m, g| binary(m, g, Binary::Add)),
    ("__mul__", |m, g| binary(m, g, Binary::Multiply)),
    ("__rmul__", |m, g| reversed(m, g, Binary::Multiply)),
];

const REVERSED: &[Entry] = &[("__reversed__", |m, mut g| m.reversed(&g.this()))];

const TEXT: &[Entry] = &[
    ("__repr__", |m, mut g| Ok(m.show(&g.this())?.into())),
    ("__str__", |m, mut g| Ok(m.string(&g.this())?.into())),
    ("__format__", |m, g| {
        let (value, format) = two(g, m)?;
        match format.as_text() {
            Some(format) => Ok(m.format(&value, format.as_str())?.into()),
            None => Err(m.type_error("__format__() argument must be str")),
        }
    }),
];

pub fn prepare(machine: &Machine) {
    let types = &machine.types;
    let add = |class: &Rc<Class>, lists: &[&[Entry]]| {
        for list in lists {
            add(machine, class, Takes::Inner, list);
        }
    };
    add(&types.int, &[EQUALITY, ORDER, NUMBER, BITS, WHOLE, TEXT]);
    add(&types.float, &[EQUALITY, ORDER, NUMBER, TEXT]);
    add(
        &types.text,
        &[EQUALITY, ORDER, ITERABLE, COLLECTION, ITEMS, JOIN, TEXT],
    );
    add(
        &types.bytes,
        &[EQUALITY, ORDER, ITERABLE, COLLECTION, ITEMS, JOIN, TEXT],
    );
    add(
        &types.tuple,
        &[EQUALITY, ORDER, ITERABLE, COLLECTION, ITEMS, JOIN, TEXT],
    );
    add(
        &types.range,
        &[EQUALITY, ITERABLE, COLLECTION, ITEMS, REVERSED, TEXT],
    );
    add(
        &types.list,
        &[
            &EQUALITY[..2],
            ORDER,
            ITERABLE,
            COLLECTION,
            ITEMS,
            CHANGE_ITEMS,
        ],
    );
    add(&types.list, &[JOIN, REVERSED, TEXT]);
    add(
        &types.list,
        &[&[("__iadd__", |m, g| change(m, g, Binary::Add))]],
    );
    add(
        &types.dict,
        &[&EQUALITY[..2], ITERABLE, COLLECTION, ITEMS, CHANGE_ITEMS],
    );
    add(&types.dict, &[REVERSED, TEXT, &BITS[2..4]]);
    add(
        &types.dict,
        &[&[("__ior__", |m, g| change(m, g, Binary::Or))]],
    );
    for class in [&types.set, &types.frozen_set] {
        add(class, &[EQUALITY, ORDER, ITERABLE, COLLECTION, BITS, TEXT]);
        add(
            class,
            &[&[("__sub__", |m, g| binary(m, g, Binary::Subtract))]],
        );
    }
    for class in [&types.set, &types.list, &types.dict] {
        class
            .fields
            .borrow_mut()
            .set_text(&machine.names.hash, Value::None);
    }
    for class in [&types.keys, &types.values, &types.items] {
        add(class, &[ITERABLE, COLLECTION, REVERSED, BITS]);
    }
}

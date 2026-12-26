//! Classes themselves, and what changes how their methods work.

use super::add;
use crate::running::machine::Machine;
use crate::values::value::{Class, Given, Outcome, Super, Takes, Value, Wrapper};
use alloc::format;
use alloc::rc::Rc;
use alloc::vec::Vec;

/// `type(value)`, or `type(name, bases, names)`.
pub fn make(machine: &Machine, kind: &Rc<Class>, mut given: Given) -> Outcome {
    let is_type = Rc::ptr_eq(kind, &machine.types.kind);
    if is_type && given.list.len() == 1 && given.named.is_empty() {
        return Ok(Value::Class(machine.class_of(&given.this())));
    }
    let options = core::mem::take(&mut given.named);
    let [name, bases, names] = given.fixed(machine, "type", ["name", "bases", "dict"], 3)?;
    let Some(name) = name.as_text() else {
        let kind = machine.type_name(&name);
        let message = format!("type.__new__() argument 1 must be str, not {kind}");
        return Err(machine.type_error(message));
    };
    let Value::Tuple(bases) = bases.plain() else {
        let kind = machine.type_name(&bases);
        let message = format!("type.__new__() argument 2 must be tuple, not {kind}");
        return Err(machine.type_error(message));
    };
    let Value::Dict(space) = names.plain() else {
        let kind = machine.type_name(&names);
        let message = format!("type.__new__() argument 3 must be dict, not {kind}");
        return Err(machine.type_error(message));
    };
    let mut classes = Vec::new();
    for base in &**bases {
        match base {
            Value::Class(class) => classes.push(class.clone()),
            _ => return Err(machine.type_error("bases must be types")),
        }
    }
    let full_name = match space.borrow().text(&machine.names.full_name) {
        Some(Value::Text(full_name)) => full_name.clone(),
        _ => name.clone(),
    };
    let mut meta = (!is_type).then(|| kind.clone());
    for class in &classes {
        if let Some(other) = &class.meta
            && meta.as_ref().is_none_or(|meta| other.comes_from(meta))
        {
            meta = Some(other.clone());
        }
    }
    // The class has the class cell already, if its body had one.
    machine.new_class(&name, full_name, classes, &space, meta, options)
}

fn wrapper(value: Wrapper) -> Value {
    Value::Wrapper(Rc::new(value))
}

pub fn make_static(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    let [function] = given.fixed(machine, "staticmethod", ["function"], 1)?;
    Ok(wrapper(Wrapper::Static(function)))
}

pub fn make_for_class(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    let [function] = given.fixed(machine, "classmethod", ["function"], 1)?;
    Ok(wrapper(Wrapper::ForClass(function)))
}

pub fn make_property(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    let [get, set, delete, documentation] =
        given.fixed(machine, "property", ["fget", "fset", "fdel", "doc"], 0)?;
    Ok(wrapper(Wrapper::Property {
        get: get.or_none(),
        set: set.or_none(),
        delete: delete.or_none(),
        documentation: documentation.or_none(),
    }))
}

pub fn make_super(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    let [class, object] = given.fixed(machine, "super", ["type", "object"], 0)?;
    match class {
        Value::Class(class) if !object.is_missing() => {
            Ok(Value::Super(Rc::new(Super { class, object })))
        }
        _ => Err(machine.error("RuntimeError", "super(): no arguments")),
    }
}

/// Makes a property with one of its functions changed.
fn changed(machine: &Machine, mut given: Given, which: usize) -> Outcome {
    let this = given.this();
    let [function] = given.fixed(machine, "property", ["function"], 1)?;
    if let Value::Wrapper(wrapper_in) = &this
        && let Wrapper::Property {
            get,
            set,
            delete,
            documentation,
        } = &**wrapper_in
    {
        let choose = |place: usize, old: &Value| {
            if place == which {
                function.clone()
            } else {
                old.clone()
            }
        };
        return Ok(wrapper(Wrapper::Property {
            get: choose(0, get),
            set: choose(1, set),
            delete: choose(2, delete),
            documentation: documentation.clone(),
        }));
    }
    Err(super::wrong_object(machine, "property", &this))
}

pub fn prepare(machine: &Machine) {
    let types = &machine.types;
    add(
        machine,
        &types.property,
        Takes::Object,
        &[
            ("getter", |machine, given| changed(machine, given, 0)),
            ("setter", |machine, given| changed(machine, given, 1)),
            ("deleter", |machine, given| changed(machine, given, 2)),
            ("__get__", |machine, mut given| {
                let this = given.this();
                let [object, _] = given.fixed(machine, "__get__", ["object", "type"], 1)?;
                machine.bind(&this, &object)
            }),
        ],
    );
    add(
        machine,
        &types.function,
        Takes::Object,
        &[
            ("__get__", |machine, mut given| {
                let this = given.this();
                let [object, _] = given.fixed(machine, "__get__", ["object", "type"], 1)?;
                if object.is_none() {
                    return Ok(this);
                }
                machine.bind(&this, &object)
            }),
            ("__call__", |machine, mut given| {
                let this = given.this();
                machine.call(&this, given)
            }),
        ],
    );
    add(
        machine,
        &types.kind,
        Takes::Object,
        &[
            ("__call__", |machine, mut given| match given.this() {
                Value::Class(class) => machine.construct_plain(&class, given),
                other => Err(super::wrong_object(machine, "__call__", &other)),
            }),
            ("mro", |machine, mut given| match given.this() {
                Value::Class(class) => {
                    let all = class.all().map(|class| Value::Class(class.clone()));
                    Ok(Value::list(all.collect()))
                }
                other => Err(super::wrong_object(machine, "mro", &other)),
            }),
            ("__instancecheck__", |machine, mut given| {
                let this = given.this();
                let [value] = given.fixed(machine, "__instancecheck__", ["instance"], 1)?;
                let class = machine.class_of(&value);
                Ok(matches!(&this, Value::Class(this) if class.comes_from(this)).into())
            }),
            ("__subclasscheck__", |machine, mut given| {
                let this = given.this();
                let [class] = given.fixed(machine, "__subclasscheck__", ["subclass"], 1)?;
                Ok(match (&this, &class) {
                    (Value::Class(this), Value::Class(class)) => class.comes_from(this).into(),
                    _ => Value::Bool(false),
                })
            }),
            ("__repr__", |machine, mut given| match given.this() {
                Value::Class(class) => Ok(machine.class_text(&class).into()),
                other => Err(super::wrong_object(machine, "__repr__", &other)),
            }),
            ("__setattr__", |machine, mut given| {
                let this = given.this();
                let [name, value] = given.fixed(machine, "__setattr__", ["name", "value"], 2)?;
                if let Some(name) = name.as_text() {
                    machine.set_plain_attribute(&this, &name, value)?;
                }
                Ok(Value::None)
            }),
        ],
    );
}

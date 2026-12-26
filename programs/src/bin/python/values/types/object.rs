//! What every object can do.

use super::{add, add_for_class};
use crate::running::machine::Machine;
use crate::values::dict::Dict;
use crate::values::value::{Class, Given, Instance, Outcome, Takes, Value, Wrapper};
use alloc::format;
use alloc::rc::Rc;
use alloc::vec::Vec;

pub fn make(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    let has_arguments = !given.list.is_empty() || !given.named.is_empty();
    let is_ignored = class.find_own(&machine.names.init).is_some();
    if has_arguments && !is_ignored {
        let name = class.name.as_str();
        return Err(machine.type_error(format!("{name}() takes no arguments")));
    }
    Ok(Value::Instance(Rc::new(Instance::new(class.clone()))))
}

pub fn make_module(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    let [name, documentation] = given.fixed(machine, "module", ["name", "doc"], 1)?;
    let module = machine.new_module(&machine.string(&name)?);
    module
        .fields
        .borrow_mut()
        .set_text(&machine.names.documentation, documentation.or_none());
    Ok(Value::Module(module))
}

/// `__new__`, which gets the class like a normal argument.
fn new(machine: &Machine, mut given: Given) -> Outcome {
    match given.this() {
        Value::Class(class) if class.comes_from(&machine.types.kind) => {
            super::class::make(machine, &class, given)
        }
        Value::Class(class) => {
            // Whoever calls this passes on arguments that are for `__init__`.
            let is_object = Rc::ptr_eq(class.built_in(), &machine.types.object);
            let given = if is_object { Given::default() } else { given };
            machine.make(&class, given)
        }
        _ => Err(machine.type_error("object.__new__(X): X is not a type object")),
    }
}

fn name_of(machine: &Machine, value: &Value) -> Outcome<Rc<crate::values::text::Text>> {
    value
        .as_text()
        .ok_or_else(|| machine.type_error("attribute name must be string"))
}

/// The names that `dir()` lists.
pub fn names(machine: &Machine, value: &Value) -> Outcome<Vec<Value>> {
    let all = core::cell::RefCell::new(Dict::new());
    let add = |fields: &crate::values::dict::SharedDict| {
        let names: Vec<Value> = fields
            .borrow()
            .iter()
            .map(|(name, _)| name.clone())
            .collect();
        names
            .into_iter()
            .try_for_each(|name| machine.put_in_set(&all, name))
    };
    let class = match value {
        Value::Class(class) => class.clone(),
        _ => machine.class_of(value),
    };
    match value {
        Value::Instance(instance) => add(&instance.fields)?,
        Value::Module(module) => add(&module.fields)?,
        Value::Function(function) => add(&function.fields)?,
        _ => {}
    }
    if !matches!(value, Value::Module(_)) {
        for class in class.all() {
            add(&class.fields)?;
        }
    }
    let names = all.borrow().iter().map(|(name, _)| name.clone()).collect();
    machine.sort(names, &Value::None, false)
}

pub fn prepare(machine: &Machine) {
    let object = &machine.types.object;
    add(
        machine,
        object,
        Takes::Object,
        &[
            ("__init__", |_, _| Ok(Value::None)),
            ("__repr__", |machine, mut given| {
                Ok(machine.plain_show(&given.this())?.into())
            }),
            ("__str__", |machine, mut given| {
                Ok(machine.show(&given.this())?.into())
            }),
            ("__eq__", |machine, mut given| {
                let this = given.this();
                let [other] = given.fixed(machine, "__eq__", ["other"], 1)?;
                Ok(if this.is(&other) {
                    true.into()
                } else {
                    Value::NotImplemented
                })
            }),
            ("__ne__", |machine, mut given| {
                let this = given.this();
                let [other] = given.fixed(machine, "__ne__", ["other"], 1)?;
                Ok((!machine.equal(&this, &other)?).into())
            }),
            ("__hash__", |_, mut given| {
                Ok(Value::Int(given.this().address().unwrap_or(0) as i64 >> 4))
            }),
            ("__format__", |machine, mut given| {
                let this = given.this();
                let [format] = given.fixed(machine, "__format__", ["format_spec"], 1)?;
                let format = name_of(machine, &format)?;
                if format.count() == 0 {
                    return Ok(machine.string(&this)?.into());
                }
                Ok(machine.plain_format(&this, format.as_str())?.into())
            }),
            ("__getattribute__", |machine, mut given| {
                let this = given.this();
                let [name] = given.fixed(machine, "__getattribute__", ["name"], 1)?;
                let name = name_of(machine, &name)?;
                if let Value::Instance(instance) = &this {
                    let class = instance.class.borrow().clone();
                    let found = machine.instance_attribute(&this, instance, &class, &name)?;
                    return found.ok_or_else(|| {
                        let (class, name) = (class.name.as_str(), name.as_str());
                        let message = format!("'{class}' object has no attribute '{name}'");
                        machine.error("AttributeError", message)
                    });
                }
                machine.attribute(&this, &name)
            }),
            ("__setattr__", |machine, mut given| {
                let this = given.this();
                let [name, value] = given.fixed(machine, "__setattr__", ["name", "value"], 2)?;
                machine.set_plain_attribute(&this, &name_of(machine, &name)?, value)?;
                Ok(Value::None)
            }),
            ("__delattr__", |machine, mut given| {
                let this = given.this();
                let [name] = given.fixed(machine, "__delattr__", ["name"], 1)?;
                machine.delete_plain_attribute(&this, &name_of(machine, &name)?)?;
                Ok(Value::None)
            }),
            ("__dir__", |machine, mut given| {
                Ok(Value::list(names(machine, &given.this())?))
            }),
        ],
    );
    add_for_class(
        machine,
        object,
        &[
            ("__init_subclass__", |machine, given| {
                given.no_names(machine, "__init_subclass__")?;
                Ok(Value::None)
            }),
            ("__subclasshook__", |_, _| Ok(Value::NotImplemented)),
        ],
    );
    let new = Value::native("__new__", new, Takes::Arguments);
    let new = Value::Wrapper(Rc::new(Wrapper::Static(new)));
    object.fields.borrow_mut().set_text(&machine.names.new, new);
}

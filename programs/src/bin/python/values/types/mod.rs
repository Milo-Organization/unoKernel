//! The classes that are built in, with their methods.

pub mod bytes;
pub mod class;
pub mod dict;
pub mod error;
pub mod float;
pub mod int;
pub mod iterators;
pub mod list;
pub mod object;
pub mod set;
mod special;
pub mod text;

use super::value::{Class, Given, Outcome, Takes, Value, Wrapper};
use crate::running::machine::Machine;
use alloc::rc::Rc;

pub type Entry = (&'static str, fn(&Machine, Given) -> Outcome);

/// Puts functions into a class.
pub fn add(machine: &Machine, class: &Rc<Class>, takes: Takes, entries: &[Entry]) {
    let mut fields = class.fields.borrow_mut();
    for (name, run) in entries {
        fields.set_text(&machine.text(name), Value::native(name, *run, takes));
    }
}

/// These get the class as their first argument.
pub fn add_for_class(machine: &Machine, class: &Rc<Class>, entries: &[Entry]) {
    let mut fields = class.fields.borrow_mut();
    for (name, run) in entries {
        let function = Value::native(name, *run, Takes::Arguments);
        let wrapper = Value::Wrapper(Rc::new(Wrapper::ForClass(function)));
        fields.set_text(&machine.text(name), wrapper);
    }
}

pub fn prepare(machine: &Machine) {
    object::prepare(machine);
    class::prepare(machine);
    special::prepare(machine);
    int::prepare(machine);
    float::prepare(machine);
    text::prepare(machine);
    bytes::prepare(machine);
    list::prepare(machine);
    dict::prepare(machine);
    set::prepare(machine);
    iterators::prepare(machine);
    error::prepare(machine);
}

/// The object of a method, and an error for something that is none.
pub fn wrong_object(machine: &Machine, name: &str, value: &Value) -> Value {
    let kind = machine.type_name(value);
    machine.type_error(alloc::format!(
        "'{name}' does not work with a '{kind}' object"
    ))
}

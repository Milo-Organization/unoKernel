//! Exceptions.

use super::{Entry, add};
use crate::running::machine::Machine;
use crate::values::value::{Class, Given, Instance, Outcome, Takes, Value};
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec;

/// All exceptions, and what they come from. The base comes first.
const CLASSES: &[(&str, &str)] = &[
    ("Exception", "BaseException"),
    ("SystemExit", "BaseException"),
    ("KeyboardInterrupt", "BaseException"),
    ("GeneratorExit", "BaseException"),
    ("ArithmeticError", "Exception"),
    ("FloatingPointError", "ArithmeticError"),
    ("OverflowError", "ArithmeticError"),
    ("ZeroDivisionError", "ArithmeticError"),
    ("AssertionError", "Exception"),
    ("AttributeError", "Exception"),
    ("BufferError", "Exception"),
    ("EOFError", "Exception"),
    ("ImportError", "Exception"),
    ("ModuleNotFoundError", "ImportError"),
    ("LookupError", "Exception"),
    ("IndexError", "LookupError"),
    ("KeyError", "LookupError"),
    ("MemoryError", "Exception"),
    ("NameError", "Exception"),
    ("UnboundLocalError", "NameError"),
    ("OSError", "Exception"),
    ("BlockingIOError", "OSError"),
    ("ConnectionError", "OSError"),
    ("BrokenPipeError", "ConnectionError"),
    ("ConnectionRefusedError", "ConnectionError"),
    ("ConnectionResetError", "ConnectionError"),
    ("FileExistsError", "OSError"),
    ("FileNotFoundError", "OSError"),
    ("InterruptedError", "OSError"),
    ("IsADirectoryError", "OSError"),
    ("NotADirectoryError", "OSError"),
    ("PermissionError", "OSError"),
    ("TimeoutError", "OSError"),
    ("ReferenceError", "Exception"),
    ("RuntimeError", "Exception"),
    ("NotImplementedError", "RuntimeError"),
    ("RecursionError", "RuntimeError"),
    ("StopIteration", "Exception"),
    ("StopAsyncIteration", "Exception"),
    ("SyntaxError", "Exception"),
    ("IndentationError", "SyntaxError"),
    ("TabError", "IndentationError"),
    ("SystemError", "Exception"),
    ("TypeError", "Exception"),
    ("ValueError", "Exception"),
    ("UnsupportedOperation", "OSError"),
    ("UnicodeError", "ValueError"),
    ("UnicodeDecodeError", "UnicodeError"),
    ("UnicodeEncodeError", "UnicodeError"),
    ("Warning", "Exception"),
    ("DeprecationWarning", "Warning"),
    ("FutureWarning", "Warning"),
    ("RuntimeWarning", "Warning"),
    ("SyntaxWarning", "Warning"),
    ("UserWarning", "Warning"),
    ("ResourceWarning", "Warning"),
];

pub fn classes(base: &Rc<Class>) -> BTreeMap<&'static str, Rc<Class>> {
    let mut classes = BTreeMap::new();
    classes.insert("BaseException", base.clone());
    for (name, parent) in CLASSES {
        let parent = classes.get(parent).unwrap_or(base).clone();
        classes.insert(name, Class::new_built_in(name, &[&parent], Some(make)));
    }
    classes
}

pub fn make(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    let mut class = class.clone();
    // The number says which error it is.
    if class.name.as_str() == "OSError"
        && let [Value::Int(number), _, ..] = given.list[..]
    {
        let name = match number {
            1 | 13 => "PermissionError",
            2 => "FileNotFoundError",
            17 => "FileExistsError",
            20 => "NotADirectoryError",
            21 => "IsADirectoryError",
            110 => "TimeoutError",
            111 => "ConnectionRefusedError",
            _ => "OSError",
        };
        class = machine.error_class(name);
    }
    let instance = Instance::new(class);
    fill(machine, &instance, given)?;
    Ok(Value::Instance(Rc::new(instance)))
}

fn fill(machine: &Machine, instance: &Instance, mut given: Given) -> Outcome<()> {
    let class = instance.class.borrow().clone();
    let is = |name: &str| class.comes_from(&machine.error_class(name));
    let first = given.list.first().cloned().unwrap_or(Value::None);
    if is("StopIteration") {
        instance.set_field(&machine.names.value, first);
    } else if is("SystemExit") {
        instance.set_field(&machine.text("code"), first);
    } else if is("OSError") && given.list.len() >= 2 {
        let fields = ["errno", "strerror", "filename"];
        for (place, field) in fields.iter().enumerate() {
            let value = given.list.get(place).cloned().unwrap_or(Value::None);
            instance.set_field(&machine.text(field), value);
        }
    } else if is("ImportError") || is("AttributeError") || is("NameError") {
        for name in ["name", "path", "obj"] {
            if let Some(value) = given.named(name) {
                instance.set_field(&machine.text(name), value);
            }
        }
    }
    if class.is_built_in {
        given.no_names(machine, class.name.as_str())?;
    }
    instance.set_field(&machine.names.args, Value::tuple(given.list));
    Ok(())
}

const METHODS: &[Entry] = &[
    ("__init__", |m, mut g| {
        if let Value::Instance(instance) = g.this() {
            fill(m, &instance, g)?;
        }
        Ok(Value::None)
    }),
    ("__str__", |m, mut g| match g.this() {
        Value::Instance(instance) => Ok(m.error_message(&instance)?.into()),
        other => Ok(m.show(&other)?.into()),
    }),
    ("with_traceback", |_, mut g| Ok(g.this())),
    ("add_note", |m, mut g| {
        let this = g.this();
        let [note] = g.fixed(m, "add_note", ["note"], 1)?;
        if let Value::Instance(instance) = &this {
            match instance.field(&m.names.notes) {
                Some(Value::List(notes)) => notes.0.borrow_mut().push(note),
                _ => instance.set_field(&m.names.notes, Value::list(vec![note])),
            }
        }
        Ok(Value::None)
    }),
];

pub fn prepare(machine: &Machine) {
    add(
        machine,
        &machine.types.base_exception,
        Takes::Object,
        METHODS,
    );
}

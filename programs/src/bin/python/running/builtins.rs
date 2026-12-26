//! The functions that every program can use without an import.

use super::machine::Machine;
use crate::modules::files;
use crate::reading::code::Code;
use crate::reading::compile::Mode;
use crate::reading::tree::Binary;
use crate::values::dict::Dict;
use crate::values::show::only_ascii;
use crate::values::text::Text;
use crate::values::types::Entry;
use crate::values::types::object::names;
use crate::values::value::{Given, Outcome, Takes, Value, Wrapper};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

fn one(machine: &Machine, given: Given, name: &str) -> Outcome {
    let [value] = given.fixed(machine, name, ["object"], 1)?;
    Ok(value)
}

fn print(machine: &Machine, mut given: Given) -> Outcome {
    let mut separator = |name: &str, usual: &str| -> Outcome<String> {
        match given.named(name) {
            None | Some(Value::None) => Ok(usual.into()),
            Some(value) => match value.as_text() {
                Some(text) => Ok(text.as_str().into()),
                None => {
                    let kind = machine.type_name(&value);
                    let message = format!("{name} must be None or a string, not {kind}");
                    Err(machine.type_error(message))
                }
            },
        }
    };
    let between = separator("sep", " ")?;
    let end = separator("end", "\n")?;
    let file = given.named("file").unwrap_or(Value::None);
    let flushes = machine.truth(&given.named("flush").unwrap_or(Value::None))?;
    given.no_names(machine, "print")?;
    let mut text = String::new();
    for (place, value) in given.list.iter().enumerate() {
        if place > 0 {
            text.push_str(&between);
        }
        match value {
            Value::Text(value) => text.push_str(value.as_str()),
            _ => text.push_str(&machine.string(value)?),
        }
    }
    text.push_str(&end);
    let file = if file.is_none() {
        machine.standard_output()
    } else {
        file
    };
    match &file {
        Value::File(file) => file.write(machine, text.as_bytes())?,
        Value::None => {}
        _ => {
            machine.call_method(&file, "write", vec![text.into()])?;
        }
    }
    if flushes {
        machine.call_method(&file, "flush", vec![])?;
    }
    Ok(Value::None)
}

impl Machine {
    /// Where `print` writes. Programs can change that.
    fn standard_output(&self) -> Value {
        let sys = self.modules.borrow().text(&self.text("sys")).cloned();
        if let Some(Value::Module(sys)) = sys
            && let Some(output) = sys.fields.borrow().text(&self.text("stdout"))
        {
            return output.clone();
        }
        Value::None
    }
}

fn in_base(machine: &Machine, given: Given, name: &str, base: u32, start: &str) -> Outcome {
    let number = machine.big(&one(machine, given, name)?)?;
    let sign = if number.is_negative() { "-" } else { "" };
    Ok(format!("{sign}{start}{}", number.absolute().text(base)).into())
}

/// For `min` and `max`.
fn best(machine: &Machine, mut given: Given, name: &str, is_least: bool) -> Outcome {
    let key = given.named("key").unwrap_or(Value::None);
    let default = given.named("default");
    given.no_names(machine, name)?;
    let values = match &given.list[..] {
        [] => {
            let message = format!("{name} expected at least 1 argument, got 0");
            return Err(machine.type_error(message));
        }
        [values] => machine.collect(values)?,
        values => values.to_vec(),
    };
    let mut found: Option<(Value, Value)> = None;
    for value in values {
        let rank = if key.is_none() {
            value.clone()
        } else {
            machine.call_with(&key, vec![value.clone()])?
        };
        let is_better = match &found {
            None => true,
            Some((best, _)) if is_least => machine.is_less(&rank, best)?,
            Some((best, _)) => machine.is_more(&rank, best)?,
        };
        if is_better {
            found = Some((rank, value));
        }
    }
    match (found, default) {
        (Some((_, value)), _) | (None, Some(value)) => Ok(value),
        (None, None) => Err(machine.value_error(format!("{name}() iterable argument is empty"))),
    }
}

fn sum(machine: &Machine, given: Given) -> Outcome {
    let [items, start] = given.fixed(machine, "sum", ["iterable", "start"], 1)?;
    if start.as_text().is_some() {
        let message = "sum() can't sum strings [use ''.join(seq) instead]";
        return Err(machine.type_error(message));
    }
    let mut total = if start.is_missing() {
        Value::Int(0)
    } else {
        start
    };
    // Python remembers what gets lost when it adds floats, after Neumaier.
    let mut lost = 0.0;
    machine.each(&items, |item| {
        total = match (&total, &item) {
            (Value::Float(old), Value::Float(_) | Value::Int(_)) => {
                let new = machine.float(&item)?;
                let sum = old + new;
                if old.abs() >= new.abs() {
                    lost += (old - sum) + new;
                } else {
                    lost += (new - sum) + old;
                }
                Value::Float(sum)
            }
            _ => machine.binary(Binary::Add, &total, &item)?,
        };
        Ok(true)
    })?;
    Ok(match total {
        Value::Float(total) if lost != 0.0 && lost.is_finite() => Value::Float(total + lost),
        total => total,
    })
}

fn name_of(machine: &Machine, name: &Value) -> Outcome<Rc<Text>> {
    name.as_text()
        .ok_or_else(|| machine.type_error("attribute name must be string"))
}

fn input(machine: &Machine, given: Given) -> Outcome {
    let [prompt] = given.fixed(machine, "input", ["prompt"], 0)?;
    let prompt = if prompt.is_missing() {
        String::new()
    } else {
        machine.string(&prompt)?
    };
    match machine.read_line(&prompt)? {
        Some(line) => Ok(line.into()),
        None => Err(machine.error("EOFError", "EOF when reading a line")),
    }
}

/// For `eval` and `exec`.
fn run_text(machine: &Machine, given: Given, name: &str) -> Outcome {
    let [source, globals, locals] =
        given.fixed(machine, name, ["source", "globals", "locals"], 1)?;
    let globals = match globals.plain() {
        Value::Dict(globals) => globals,
        _ => machine.globals.borrow().clone(),
    };
    let locals = match locals.plain() {
        Value::Dict(locals) if !Rc::ptr_eq(&locals, &globals) => Some(locals),
        _ => None,
    };
    if let Value::Opaque(any) = &source
        && let Ok(code) = any.clone().downcast::<Code>()
    {
        let result = machine.run_code(code, &globals, locals)?;
        return Ok(if name == "eval" { result } else { Value::None });
    }
    let Some(source) = source.as_text() else {
        let message = format!("{name}() arg 1 must be a string, bytes or code object");
        return Err(machine.type_error(message));
    };
    let mode = if locals.is_some() {
        Mode::Names
    } else {
        Mode::Module
    };
    if name == "eval" {
        machine.evaluate(source.as_str().trim(), &globals, locals)
    } else {
        machine.execute(source.as_str(), "<string>", &globals, locals, mode)?;
        Ok(Value::None)
    }
}

/// Makes something that `eval` and `exec` can run more than once.
fn compile(machine: &Machine, given: Given) -> Outcome {
    let names = [
        "source",
        "filename",
        "mode",
        "flags",
        "dont_inherit",
        "optimize",
    ];
    let [source, file, mode, ..] = given.fixed(machine, "compile", names, 3)?;
    let source = match source.plain() {
        Value::Bytes(bytes) => machine.decode(&bytes, "utf-8", "strict")?,
        source => crate::values::types::text::text_of(machine, &source)?
            .as_str()
            .into(),
    };
    let (file, mode) = (machine.string(&file)?, machine.string(&mode)?);
    if !matches!(&*mode, "exec" | "eval" | "single") {
        let message = "compile() mode must be 'exec', 'eval' or 'single'";
        return Err(machine.value_error(message));
    }
    Ok(Value::Opaque(machine.compile(
        &source,
        &file,
        mode == "eval",
    )?))
}

fn iter(machine: &Machine, given: Given) -> Outcome {
    let [value, end] = given.fixed(machine, "iter", ["object", "sentinel"], 1)?;
    if end.is_missing() {
        return machine.iterate(&value);
    }
    Ok(Value::steps("callable_iterator", move |machine| {
        let result = machine.call_with(&value, vec![])?;
        Ok((!machine.equal(&result, &end)?).then_some(result))
    }))
}

const FUNCTIONS: &[Entry] = &[
    ("print", print),
    ("input", input),
    ("open", files::open),
    ("len", |m, g| Ok(m.length(&one(m, g, "len")?)?.into())),
    ("repr", |m, g| Ok(m.show(&one(m, g, "repr")?)?.into())),
    ("ascii", |m, g| {
        Ok(only_ascii(&m.show(&one(m, g, "ascii")?)?).into())
    }),
    ("abs", |m, g| m.absolute(&one(m, g, "abs")?)),
    ("hash", |m, g| {
        let hash = m.hash(&one(m, g, "hash")?)? as i64;
        // Python itself needs this one for errors.
        Ok(Value::Int(if hash == -1 { -2 } else { hash }))
    }),
    ("id", |m, g| {
        let value = one(m, g, "id")?;
        Ok(match value.address() {
            Some(address) => address.into(),
            None => Value::Int((m.hash(&value)? << 4 | 1) as i64 & i64::MAX),
        })
    }),
    ("callable", |m, g| {
        Ok(m.is_callable(&one(m, g, "callable")?).into())
    }),
    ("iter", iter),
    ("next", |m, g| {
        let [iterator, default] = g.fixed(m, "next", ["iterator", "default"], 1)?;
        match m.next_or_stop(&iterator) {
            Err(error) if !default.is_missing() && m.is_error(&error, "StopIteration") => {
                Ok(default)
            }
            result => result,
        }
    }),
    ("sum", sum),
    ("min", |m, g| best(m, g, "min", true)),
    ("max", |m, g| best(m, g, "max", false)),
    ("sorted", |m, mut g| {
        let key = g.named("key").unwrap_or(Value::None);
        let is_reversed = m.truth(&g.named("reverse").unwrap_or(Value::None))?;
        let [items] = g.fixed(m, "sorted", ["iterable"], 1)?;
        Ok(Value::list(m.sort(
            m.collect(&items)?,
            &key,
            is_reversed,
        )?))
    }),
    ("any", |m, g| {
        let mut found = false;
        m.each(&one(m, g, "any")?, |value| {
            found = m.truth(&value)?;
            Ok(!found)
        })?;
        Ok(found.into())
    }),
    ("all", |m, g| {
        let mut fits = true;
        m.each(&one(m, g, "all")?, |value| {
            fits = m.truth(&value)?;
            Ok(fits)
        })?;
        Ok(fits.into())
    }),
    ("chr", |m, g| {
        let code = m.index(&one(m, g, "chr")?)?;
        let letter = u32::try_from(code).ok().and_then(char::from_u32);
        match letter {
            Some(letter) => Ok(String::from(letter).into()),
            None => Err(m.value_error("chr() arg not in range(0x110000)")),
        }
    }),
    ("ord", |m, g| {
        let value = one(m, g, "ord")?;
        match value.plain() {
            Value::Text(text) if text.count() == 1 => Ok(Value::Int(
                text.character(0).map_or(0, |letter| letter as i64),
            )),
            Value::Text(text) => {
                let count = text.count();
                Err(m.type_error(format!(
                    "ord() expected a character, but string of length {count} found"
                )))
            }
            Value::Bytes(bytes) if bytes.len() == 1 => Ok(Value::Int(bytes[0].into())),
            _ => {
                let name = m.type_name(&value);
                let message = format!("ord() expected string of length 1, but {name} found");
                Err(m.type_error(message))
            }
        }
    }),
    ("bin", |m, g| in_base(m, g, "bin", 2, "0b")),
    ("oct", |m, g| in_base(m, g, "oct", 8, "0o")),
    ("hex", |m, g| in_base(m, g, "hex", 16, "0x")),
    ("round", |m, g| {
        let [number, digits] = g.fixed(m, "round", ["number", "ndigits"], 1)?;
        m.round(&number, &digits.or_none())
    }),
    ("pow", |m, g| {
        let [base, power, modulus] = g.fixed(m, "pow", ["base", "exp", "mod"], 2)?;
        m.power(&base, &power, &modulus.or_none())
    }),
    ("divmod", |m, g| {
        let [left, right] = g.fixed(m, "divmod", ["x", "y"], 2)?;
        m.divide_both(&left, &right)
    }),
    ("isinstance", |m, g| {
        let [value, class] = g.fixed(m, "isinstance", ["object", "class"], 2)?;
        Ok(m.is_instance(&value, &class)?.into())
    }),
    ("issubclass", |m, g| {
        let [value, class] = g.fixed(m, "issubclass", ["class", "other"], 2)?;
        Ok(m.is_subclass(&value, &class)?.into())
    }),
    ("getattr", |m, g| {
        let [object, name, default] = g.fixed(m, "getattr", ["object", "name", "default"], 2)?;
        let name = name_of(m, &name)?;
        if default.is_missing() {
            return m.attribute(&object, &name);
        }
        Ok(m.find_or_none(&object, &name)?.unwrap_or(default))
    }),
    ("hasattr", |m, g| {
        let [object, name] = g.fixed(m, "hasattr", ["object", "name"], 2)?;
        Ok(m.find_or_none(&object, &name_of(m, &name)?)?
            .is_some()
            .into())
    }),
    ("setattr", |m, g| {
        let [object, name, value] = g.fixed(m, "setattr", ["object", "name", "value"], 3)?;
        m.set_attribute(&object, &name_of(m, &name)?, value)?;
        Ok(Value::None)
    }),
    ("delattr", |m, g| {
        let [object, name] = g.fixed(m, "delattr", ["object", "name"], 2)?;
        m.delete_attribute(&object, &name_of(m, &name)?)?;
        Ok(Value::None)
    }),
    ("format", |m, g| {
        let [value, format] = g.fixed(m, "format", ["value", "format_spec"], 1)?;
        let format = if format.is_missing() {
            String::new()
        } else {
            m.string(&format)?
        };
        Ok(m.format(&value, &format)?.into())
    }),
    ("dir", |m, g| {
        let [object] = g.fixed(m, "dir", ["object"], 0)?;
        if object.is_missing() {
            let globals = m.globals.borrow().clone();
            let names = globals
                .borrow()
                .iter()
                .map(|(name, _)| name.clone())
                .collect();
            return Ok(Value::list(m.sort(names, &Value::None, false)?));
        }
        if let Some(own) = m.call_own(&object, &m.text("__dir__"), vec![])? {
            return Ok(Value::list(m.sort(
                m.collect(&own)?,
                &Value::None,
                false,
            )?));
        }
        Ok(Value::list(names(m, &object)?))
    }),
    ("vars", |m, g| {
        m.attribute(&one(m, g, "vars")?, &m.names.dict)
    }),
    ("globals", |m, _| {
        Ok(Value::Dict(m.globals.borrow().clone()))
    }),
    ("eval", |m, g| run_text(m, g, "eval")),
    ("exec", |m, g| run_text(m, g, "exec")),
    ("compile", compile),
    // This makes a copy, so it is only good for reading.
    ("memoryview", |m, g| {
        let [object] = g.fixed(m, "memoryview", ["object"], 1)?;
        Ok(Value::bytes(crate::values::types::bytes::bytes_of(
            m, &object,
        )?))
    }),
    ("exit", |m, g| Err(m.error_with("SystemExit", g.list))),
    ("quit", |m, g| Err(m.error_with("SystemExit", g.list))),
    ("help", |m, g| {
        let [value] = g.fixed(m, "help", ["object"], 0)?;
        let mut text =
            String::from("Type help(something) to read about a function, a class or a module.\n");
        if !value.is_missing() {
            text = m.show(&value)?;
            let documentation = m.find_or_none(&value, &m.names.documentation)?;
            if let Some(documentation) = documentation.and_then(|value| value.as_text()) {
                text = format!("{text}\n\n{}", documentation.as_str());
            }
            text.push('\n');
        }
        m.write(&text);
        Ok(Value::None)
    }),
    ("__import__", |m, g| {
        let names = ["name", "globals", "locals", "fromlist", "level"];
        let [name, ..] = g.fixed(m, "__import__", names, 1)?;
        let globals = m.globals.borrow().clone();
        m.import(&name_of(m, &name)?, &globals, false)
    }),
];

pub fn prepare(machine: &Machine) {
    let mut builtins = machine.builtins.borrow_mut();
    for (name, run) in FUNCTIONS {
        let function = Value::native(name, *run, Takes::Arguments);
        builtins.set_text(&machine.text(name), function);
    }
    let types = &machine.types;
    let classes = [
        &types.object,
        &types.kind,
        &types.int,
        &types.bool,
        &types.float,
        &types.text,
        &types.bytes,
        &types.list,
        &types.tuple,
        &types.dict,
        &types.set,
        &types.frozen_set,
        &types.range,
        &types.slice,
        &types.enumerate,
        &types.zip,
        &types.map,
        &types.filter,
        &types.reversed,
        &types.property,
        &types.static_method,
        &types.class_method,
        &types.super_class,
    ];
    for class in classes.into_iter().chain(machine.error_classes()) {
        builtins.set_text(
            &machine.text(class.name.as_str()),
            Value::Class(class.clone()),
        );
    }
    let error = Value::Class(machine.error_class("OSError"));
    builtins.set_text(&machine.text("IOError"), error.clone());
    builtins.set_text(&machine.text("EnvironmentError"), error);
    let unsupported = machine.text("UnsupportedOperation");
    builtins.remove_text(&unsupported);
    // Classes with `[T]` after their name take types that way, and nothing happens.
    let own = Value::native(
        "__class_getitem__",
        |_, mut given| Ok(given.this()),
        Takes::Object,
    );
    let own = Value::Wrapper(Rc::new(Wrapper::ForClass(own)));
    builtins.set_text(&machine.text("__generic__"), own);
    builtins.set_text(&machine.text("NotImplemented"), Value::NotImplemented);
    builtins.set_text(&machine.text("Ellipsis"), Value::Dots);
    builtins.set_text(&machine.text("__debug__"), Value::Bool(true));
    builtins.set_text(&machine.names.name, "builtins".into());
    drop(builtins);
    files::prepare(machine);
}

/// An empty dictionary for the names of a module.
pub fn new_names(machine: &Machine, name: &str) -> crate::values::dict::SharedDict {
    let mut names = Dict::new();
    names.set_text(&machine.names.name, Value::Text(machine.text(name)));
    names.set_text(&machine.names.documentation, Value::None);
    names.shared()
}

/// Everything that a list of values is made of, for functions of modules.
pub fn floats_of(machine: &Machine, value: &Value) -> Outcome<Vec<f64>> {
    let values = machine.collect(value)?;
    values.iter().map(|value| machine.float(value)).collect()
}

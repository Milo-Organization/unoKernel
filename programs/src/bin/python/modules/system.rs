//! The modules `sys` and `io`.

use super::files::{FileKind, OpenFile};
use super::text;
use crate::running::machine::Machine;
use crate::values::types::Entry;
use crate::values::types::bytes::bytes_of;
use crate::values::value::{Given, Module, Outcome, Value};
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

const FUNCTIONS: &[Entry] = &[
    ("exit", |m, g| Err(m.error_with("SystemExit", g.list))),
    ("getrecursionlimit", |m, _| Ok(m.deepest.get().into())),
    ("setrecursionlimit", |m, g| {
        let [limit] = g.fixed(m, "setrecursionlimit", ["limit"], 1)?;
        let limit = m.index(&limit)?;
        if limit < 1 {
            return Err(m.value_error("recursion limit must be greater or equal than 1"));
        }
        m.deepest.set(limit as usize);
        Ok(Value::None)
    }),
    ("getsizeof", |m, g| {
        let [value, _] = g.fixed(m, "getsizeof", ["object", "default"], 1)?;
        let items = match value.plain() {
            Value::Text(text) => text.as_str().len(),
            Value::Bytes(bytes) => bytes.len(),
            value => m.length(&value).unwrap_or(0) * size_of::<Value>(),
        };
        Ok((size_of::<Value>() * 2 + items).into())
    }),
    ("exc_info", |m, _| {
        let error = m.handled.borrow().last().cloned().unwrap_or(Value::None);
        let class = match &error {
            Value::None => Value::None,
            error => Value::Class(m.class_of(error)),
        };
        Ok(Value::tuple(vec![class, error, Value::None]))
    }),
    ("exception", |m, _| {
        Ok(m.handled.borrow().last().cloned().unwrap_or(Value::None))
    }),
    ("intern", |m, g| {
        let [value] = g.fixed(m, "intern", ["string"], 1)?;
        Ok(value)
    }),
    // For the module `traceback`.
    ("_describe", |m, g| {
        let [error] = g.fixed(m, "_describe", ["error"], 1)?;
        Ok(m.describe_error(&error).into())
    }),
    ("_describe_line", |m, g| {
        let [error] = g.fixed(m, "_describe_line", ["error"], 1)?;
        Ok(m.error_line(&error).into())
    }),
    // For the module `runpy`.
    ("_find", |m, g| {
        let [name] = g.fixed(m, "_find", ["name"], 1)?;
        let (source, file, is_package) = m.find_module(&text(m, &name)?)?;
        Ok(Value::tuple(vec![
            source.into(),
            file.into(),
            is_package.into(),
        ]))
    }),
    ("_modules", |_, _| {
        Ok(Value::list(super::names().map(Value::from).collect()))
    }),
];

pub fn fill(machine: &Machine, module: &Rc<Module>) -> Outcome<()> {
    super::add(machine, module, FUNCTIONS);
    let file = |kind, path| Value::File(Rc::new(OpenFile::new(kind, path, true, Vec::new())));
    let arguments = machine.arguments.borrow().clone();
    let first = arguments.first().and_then(Value::as_text);
    let folder = first.as_ref().map_or("", |path| {
        path.as_str()
            .rsplit_once('/')
            .map_or("", |(folder, _)| folder)
    });
    let output = file(FileKind::Output, "<stdout>");
    let fields = [
        ("argv", Value::list(arguments.clone())),
        ("path", Value::list(vec![folder.into(), "/python".into()])),
        ("modules", Value::Dict(machine.modules.clone())),
        ("stdin", file(FileKind::Input, "<stdin>")),
        ("stdout", output.clone()),
        ("__stdout__", output),
        ("stderr", file(FileKind::Output, "<stderr>")),
        ("maxsize", Value::Int(i64::MAX)),
        ("maxunicode", Value::Int(0x10FFFF)),
        ("byteorder", "little".into()),
        ("platform", "unokernel".into()),
        ("executable", "python".into()),
        (
            "version",
            concat!("3.15.0 (unoKernel ", env!("CARGO_PKG_VERSION"), ")").into(),
        ),
        ("hexversion", Value::Int(0x030F_00F0)),
    ];
    let mut own = module.fields.borrow_mut();
    for (name, value) in fields {
        own.set_text(&machine.text(name), value);
    }
    drop(own);
    // The version and what floats can do have names for their parts.
    machine.execute(
        include_str!("../library/system.py"),
        "<built-in sys>",
        &module.fields,
        None,
        crate::reading::compile::Mode::Module,
    )?;
    Ok(())
}

fn string_file(machine: &Machine, given: Given) -> Outcome {
    let [content, _] = given.fixed(machine, "StringIO", ["initial_value", "newline"], 0)?;
    let content = match &content {
        Value::Missing | Value::None => "".into(),
        content => text(machine, content)?,
    };
    let file = OpenFile::new(FileKind::Memory, "", true, content.into_bytes());
    Ok(Value::File(Rc::new(file)))
}

fn bytes_file(machine: &Machine, given: Given) -> Outcome {
    let [content] = given.fixed(machine, "BytesIO", ["initial_bytes"], 0)?;
    let content = match &content {
        Value::Missing | Value::None => Vec::new(),
        content => bytes_of(machine, content)?.to_vec(),
    };
    Ok(Value::File(Rc::new(OpenFile::new(
        FileKind::Memory,
        "",
        false,
        content,
    ))))
}

pub fn fill_io(machine: &Machine, module: &Rc<Module>) {
    let functions: &[Entry] = &[
        ("StringIO", string_file),
        ("BytesIO", bytes_file),
        ("open", super::files::open),
    ];
    super::add(machine, module, functions);
    let mut fields = module.fields.borrow_mut();
    let unsupported = Value::Class(machine.error_class("UnsupportedOperation"));
    fields.set_text(&machine.text("UnsupportedOperation"), unsupported);
    let file = Value::Class(machine.types.file.clone());
    for name in ["IOBase", "TextIOBase", "TextIOWrapper"] {
        fields.set_text(&machine.text(name), file.clone());
    }
}

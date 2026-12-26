//! The modules that come with this. Some of them are written in Python.

mod data;
pub mod files;
mod json;
mod math;
mod net;
mod os;
mod random;
mod re;
mod system;
mod time;

use super::running::machine::Machine;
use super::values::types::Entry;
use super::values::value::{Module, Outcome, Takes, Value};
use alloc::rc::Rc;
use alloc::string::String;

macro_rules! library {
    ($($name:literal = $file:literal,)*) => {
        const LIBRARY: &[(&str, &str)] =
            &[$(($name, include_str!(concat!("../library/", $file, ".py"))),)*];
    };
}

library! {
    "__future__" = "future",
    "_bytearray" = "bytearray",
    "_complex" = "complex",
    "abc" = "abc",
    "argparse" = "argparse",
    "array" = "array",
    "atexit" = "atexit",
    "base64" = "base64",
    "binascii" = "binascii",
    "bisect" = "bisect",
    "calendar" = "calendar",
    "cmath" = "cmath",
    "collections" = "collections",
    "collections.abc" = "collections_abc",
    "colorsys" = "colorsys",
    "contextlib" = "contextlib",
    "copy" = "copy",
    "csv" = "csv",
    "dataclasses" = "dataclasses",
    "datetime" = "datetime",
    "decimal" = "decimal",
    "enum" = "enum",
    "fnmatch" = "fnmatch",
    "fractions" = "fractions",
    "functools" = "functools",
    "getpass" = "getpass",
    "glob" = "glob",
    "gzip" = "gzip",
    "hashlib" = "hashlib",
    "heapq" = "heapq",
    "hmac" = "hmac",
    "html" = "html",
    "inspect" = "inspect",
    "itertools" = "itertools",
    "json" = "json",
    "keyword" = "keyword",
    "logging" = "logging",
    "numbers" = "numbers",
    "operator" = "operator",
    "os" = "os",
    "pathlib" = "pathlib",
    "platform" = "platform",
    "posixpath" = "posixpath",
    "pprint" = "pprint",
    "queue" = "queue",
    "random" = "random",
    "re" = "re",
    "runpy" = "runpy",
    "secrets" = "secrets",
    "shutil" = "shutil",
    "socket" = "socket",
    "statistics" = "statistics",
    "string" = "string",
    "struct" = "struct",
    "tempfile" = "tempfile",
    "textwrap" = "textwrap",
    "threading" = "threading",
    "time" = "time",
    "timeit" = "timeit",
    "traceback" = "traceback",
    "types" = "types",
    "typing" = "typing",
    "unittest" = "unittest",
    "urllib" = "urllib",
    "urllib.error" = "urllib_error",
    "urllib.parse" = "urllib_parse",
    "urllib.request" = "urllib_request",
    "uuid" = "uuid",
    "warnings" = "warnings",
    "weakref" = "weakref",
    "zlib" = "zlib",
}

/// The source of a module that is written in Python.
pub fn source(name: &str) -> Option<&'static str> {
    LIBRARY
        .iter()
        .find(|(own, _)| *own == name)
        .map(|(_, source)| *source)
}

/// Whether there are modules inside of this one.
pub fn has_more(name: &str) -> bool {
    LIBRARY.iter().any(|(own, _)| {
        own.strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('.'))
    })
}

/// The names of all modules, for people.
pub fn names() -> impl Iterator<Item = &'static str> {
    let own = LIBRARY.iter().map(|(name, _)| *name);
    own.chain(["builtins", "io", "math", "sys"])
        .filter(|name| !name.starts_with('_'))
}

/// Makes a module that is written in Rust, if there is one with this name.
pub fn native(machine: &Machine, name: &str) -> Outcome<Option<Rc<Module>>> {
    let module = machine.new_module(name);
    match name {
        "builtins" => {
            return Ok(Some(Rc::new(Module {
                name: machine.text(name),
                fields: machine.builtins.clone(),
            })));
        }
        "sys" => system::fill(machine, &module)?,
        "io" => system::fill_io(machine, &module),
        "math" => math::fill(machine, &module),
        "_time" => add(machine, &module, time::FUNCTIONS),
        "_os" => add(machine, &module, os::FUNCTIONS),
        "_random" => add(machine, &module, random::FUNCTIONS),
        "_re" => add(machine, &module, re::FUNCTIONS),
        "_json" => add(machine, &module, json::FUNCTIONS),
        "_data" => add(machine, &module, data::FUNCTIONS),
        "_net" => add(machine, &module, net::FUNCTIONS),
        _ => return Ok(None),
    }
    Ok(Some(module))
}

fn add(machine: &Machine, module: &Module, functions: &[Entry]) {
    let mut fields = module.fields.borrow_mut();
    for (name, run) in functions {
        fields.set_text(
            &machine.text(name),
            Value::native(name, *run, Takes::Arguments),
        );
    }
}

fn text(machine: &Machine, value: &Value) -> Outcome<String> {
    Ok(super::values::types::text::text_of(machine, value)?
        .as_str()
        .into())
}

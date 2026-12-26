//! Files, folders and programs. The rest of `os` is written in Python.

use super::files::{path_of, system_error};
use super::text;
use crate::running::machine::Machine;
use crate::values::types::Entry;
use crate::values::value::{Given, Outcome, Value};
use alloc::vec;
use alloc::vec::Vec;
use uno::files::{self, FileInfo, MAX_PATH};
use uno::{Ending, Error, Program};

fn path(machine: &Machine, given: Given, name: &str) -> Outcome<alloc::string::String> {
    let [path] = given.fixed(machine, name, ["path"], 1)?;
    path_of(machine, &path)
}

fn done(machine: &Machine, result: Result<(), Error>, path: &str) -> Outcome {
    match result {
        Ok(()) => Ok(Value::None),
        Err(error) => Err(system_error(machine, error, path)),
    }
}

/// Whether it is a folder, the size, and when it changed.
fn about(info: &FileInfo) -> Value {
    let (size, changed) = (info.size as i64, info.changed as i64);
    Value::tuple(vec![
        info.is_folder().into(),
        Value::Int(size),
        Value::Int(changed),
    ])
}

pub const FUNCTIONS: &[Entry] = &[
    (
        "getcwd",
        |_, _| Ok(files::folder(&mut [0; MAX_PATH]).into()),
    ),
    ("chdir", |m, g| {
        let path = path(m, g, "chdir")?;
        done(m, files::set_folder(&path), &path)
    }),
    ("mkdir", |m, g| {
        let path = path(m, g, "mkdir")?;
        done(m, files::make_folder(&path), &path)
    }),
    ("remove", |m, g| {
        let path = path(m, g, "remove")?;
        if files::describe(&path).is_ok_and(|info| info.is_folder()) {
            return Err(system_error(m, Error::IsAFolder, &path));
        }
        done(m, files::remove(&path), &path)
    }),
    ("rmdir", |m, g| {
        let path = path(m, g, "rmdir")?;
        if files::describe(&path).is_ok_and(|info| !info.is_folder()) {
            return Err(system_error(m, Error::NotAFolder, &path));
        }
        done(m, files::remove(&path), &path)
    }),
    ("rename", |m, g| {
        let [from, to] = g.fixed(m, "rename", ["src", "dst"], 2)?;
        let (from, to) = (path_of(m, &from)?, path_of(m, &to)?);
        done(m, files::move_to(&from, &to), &from)
    }),
    ("describe", |m, g| {
        let path = path(m, g, "stat")?;
        match files::describe(&path) {
            Ok(info) => Ok(about(&info)),
            Err(error) => Err(system_error(m, error, &path)),
        }
    }),
    ("list", |m, g| {
        let path = path(m, g, "listdir")?;
        let mut all = Vec::new();
        for info in files::list(&path) {
            let info = info.map_err(|error| system_error(m, error, &path))?;
            all.push(Value::tuple(vec![info.name().into(), about(&info)]));
        }
        Ok(Value::list(all))
    }),
    ("home", |_, _| Ok(uno::users::home().as_str().into())),
    ("user", |_, _| {
        let own = uno::users::who().user;
        let account = uno::users::accounts().find(|account| account.number == u32::from(own));
        Ok(account.map_or(Value::None, |account| account.name().into()))
    }),
    ("device", |_, _| {
        Ok(uno::users::device_name(&mut [0; uno::abi::MAX_ACCOUNT_NAME]).into())
    }),
    ("processors", |_, _| Ok(uno::system::processors().into())),
    ("memory", |_, _| {
        let (all, free) = uno::memory();
        Ok(Value::tuple(vec![
            Value::Int(all as i64),
            Value::Int(free as i64),
        ]))
    }),
    ("clear", |m, _| {
        m.flush();
        uno::clear_screen();
        Ok(Value::None)
    }),
    // Runs a program, and waits for it to end.
    ("run", |m, g| {
        let [name, argument] = g.fixed(m, "run", ["name", "argument"], 1)?;
        let name = text(m, &name)?;
        let argument = if argument.is_missing() {
            "".into()
        } else {
            text(m, &argument)?
        };
        m.flush();
        let program = Program::start(&name, &argument).and_then(Program::wait);
        match program {
            Ok(Ending::Exited(code)) => Ok(Value::Int(code.into())),
            Ok(_) => Ok(Value::Int(-1)),
            Err(error) => Err(system_error(m, error, &name)),
        }
    }),
];

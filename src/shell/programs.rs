//! Commands that start and stop programs.

use super::people;
use crate::abi::Ending;
use crate::cpu::processors;
use crate::{print, println, process::program, process::task, users::sudo};

pub(super) fn list_programs() {
    let mut names = program::names().peekable();
    if names.peek().is_none() {
        println!("there is no folder with programs next to the kernel");
    }
    names.for_each(|name| println!("  {name}"));
}

/// Starts a program from a line with its name and argument. Reports problems.
pub(super) fn begin(line: &str, parent: Option<u64>) -> Option<(&str, u64)> {
    if line.is_empty() {
        println!("which program? try \"programs\" for a list");
        return None;
    }
    let (name, argument) = line.split_once(' ').unwrap_or((line, ""));
    match program::start(name, argument.trim_start(), parent, None) {
        Ok(id) => Some((name, id)),
        Err(error) => {
            println!("cannot run \"{name}\": {error}");
            None
        }
    }
}

pub(super) fn run_program(line: &str) {
    let Some((name, id)) = begin(line, Some(task::current_id())) else {
        return;
    };
    sudo::set_prompt(true);
    let ending = loop {
        match task::wait_for_program_or(id, sudo::is_for_prompt) {
            Ok(Some(ending)) => break Ok(ending),
            Ok(None) => people::decide(),
            Err(error) => break Err(error),
        }
    };
    sudo::set_prompt(false);
    people::check_guard(id);
    match ending {
        Ok(Ending::Exited(code)) if code != 0 => println!("{name} ended with code {code}"),
        Ok(Ending::Stopped) => println!("\n{name} was stopped"),
        // The kernel has reported crashes already.
        _ => {}
    }
}

pub(super) fn start_program(line: &str) {
    if let Some((name, id)) = begin(line, None) {
        println!("{name} is task {id}");
    }
}

pub(super) fn list_tasks() {
    for task in task::describe_all() {
        let kind = if task.is_program { "program" } else { "kernel" };
        print!("  {:<5}{kind:<9}{:<9}{}", task.id, task.state, task.name);
        if task.threads > 1 {
            print!(", {} threads", task.threads);
        }
        match task.processor {
            Some(processor) if processors::count() > 1 => println!(" (on thread {processor})"),
            _ => println!(),
        }
    }
}

pub(super) fn stop_program(number: &str) {
    let result = number.parse().map(task::stop_other);
    if result != Ok(Ok(())) {
        println!("there is no program with this number, try \"tasks\"");
    }
}

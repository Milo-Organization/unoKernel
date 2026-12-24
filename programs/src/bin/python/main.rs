//! Runs programs that are written in Python.
//!
//! `python` alone lets someone type code, `python file.py` runs a file, and
//! `python -c "code"` runs what comes after it. This has its own parser, compiler and
//! machine, and common modules. It has no `async` and no `pip`.

#![no_std]
#![no_main]

extern crate alloc;

mod attributes;
mod big;
mod builtins;
mod call;
mod code;
mod compile;
mod console;
mod dict;
mod files;
mod floats;
mod format;
mod import;
mod machine;
mod modules;
mod operate;
mod parse;
mod prompt;
mod run;
mod scopes;
mod sequence;
mod show;
mod text;
mod tokens;
mod tree;
mod types;
mod value;

use alloc::string::String;
use alloc::vec::Vec;
use compile::Mode;
use machine::Machine;
use uno::println;
use value::*;

#[global_allocator]
static HEAP: uno::Heap = uno::Heap::new();

uno::program!(main);

const HELP: &str = "python                  type code, and see what it does
python file.py words    run a file
python -c \"code\" words  run some code
python -m module words  run a module";

/// Splits what comes after the name of the program. Quotes keep spaces together.
fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        match (letter, quote) {
            ('\\', _)
                if letters
                    .peek()
                    .is_some_and(|next| matches!(next, '"' | '\\')) =>
            {
                word.get_or_insert_default().extend(letters.next());
            }
            (letter, Some(end)) if letter == end => quote = None,
            ('"' | '\'', None) => {
                quote = Some(letter);
                word.get_or_insert_default();
            }
            (' ', None) => words.extend(word.take()),
            _ => word.get_or_insert_default().push(letter),
        }
    }
    words.extend(word);
    words
}

fn main(argument: &str) {
    let words = words(argument);
    // A program can wait for that, and the prompt goes on after it.
    uno::take_stop(true);
    let thread = uno::threads::start_with_stack(machine::STACK, move || {
        let start = 0u8;
        let machine = Machine::new();
        machine.stack_start.set(&raw const start as usize);
        let code = run(&machine, &words);
        machine.finish();
        code
    });
    match thread {
        // Everything else gets freed when the program ends.
        Ok(thread) => uno::exit(thread.wait()),
        Err(error) => {
            println!("Python cannot start: {error}.");
            uno::exit(1);
        }
    }
}

/// Runs what someone wants. Returns the code for the end of the program.
fn run(machine: &Machine, words: &[String]) -> u32 {
    let texts = |words: &[String]| words.iter().map(|word| word.as_str().into()).collect();
    let globals = builtins::new_names(machine, "__main__");
    let main = Value::Module(alloc::rc::Rc::new(Module {
        name: machine.text("__main__"),
        fields: globals.clone(),
    }));
    machine
        .modules
        .borrow_mut()
        .set_text(&machine.text("__main__"), main);
    let (source, file) = match words {
        [] => {
            *machine.arguments.borrow_mut() = alloc::vec!["".into()];
            if let Err(error) = machine.import(&machine.text("sys"), &globals, true) {
                return end(machine, &error);
            }
            return prompt::run(machine, &globals);
        }
        [option, ..] if matches!(&**option, "-h" | "--help") => {
            println!("{HELP}");
            return 0;
        }
        [option, ..] if matches!(&**option, "-V" | "--version") => {
            println!("Python 3.15.0");
            return 0;
        }
        [option, code, rest @ ..] if option == "-c" => {
            let mut arguments: Vec<Value> = texts(rest);
            arguments.insert(0, "-c".into());
            *machine.arguments.borrow_mut() = arguments;
            (code.clone(), String::from("<string>"))
        }
        [option, name, rest @ ..] if option == "-m" => {
            let mut arguments: Vec<Value> = texts(rest);
            arguments.insert(0, name.as_str().into());
            *machine.arguments.borrow_mut() = arguments;
            let source = "import sys, runpy; runpy._run(sys.argv[0], globals())";
            (source.into(), String::from("<string>"))
        }
        [option, ..] if option.starts_with('-') => {
            println!("There is no option {option}.\n{HELP}");
            return 2;
        }
        [path, ..] => {
            *machine.arguments.borrow_mut() = texts(words);
            let source = files::read_all(path)
                .map_err(|error| files::system_error(machine, error, path))
                .and_then(|content| machine.decode(&content, "utf-8", "strict"));
            match source {
                Ok(source) => (source, path.clone()),
                Err(error) => {
                    // Without the name at the end, because that is there already.
                    let line = machine.string(&error).unwrap_or_default();
                    let reason = line
                        .rsplit_once(": ")
                        .map_or(&line[..], |(reason, _)| reason);
                    println!("python: can't open file '{path}': {reason}");
                    return 2;
                }
            }
        }
    };
    globals
        .borrow_mut()
        .set_text(&machine.names.file, file.as_str().into());
    // This makes the list of folders with modules.
    let result = machine
        .import(&machine.text("sys"), &globals, true)
        .and_then(|_| machine.execute(&source, &file, &globals, None, Mode::Module));
    let code = match result {
        Ok(_) => 0,
        Err(error) => end(machine, &error),
    };
    // What the program wants to have done at its end.
    let last = machine
        .modules
        .borrow()
        .text(&machine.text("atexit"))
        .cloned();
    if let Some(module) = last {
        let action = machine.attribute(&module, &machine.text("_run_exitfuncs"));
        if let Err(error) = action.and_then(|action| machine.call(&action, Given::default())) {
            end(machine, &error);
        }
    }
    code
}

/// Shows an exception that nothing has caught. Returns the code for the end.
pub fn end(machine: &Machine, error: &Value) -> u32 {
    if !machine.is_error(error, "SystemExit") {
        machine.write(&machine.describe_error(error));
        return 1;
    }
    let code = machine.find_attribute(error, &machine.text("code"));
    match code.ok().flatten() {
        None | Some(Value::None) => 0,
        Some(Value::Int(code)) => code as u32,
        Some(code) => {
            if let Ok(text) = machine.string(&code) {
                machine.write(&text);
                machine.write("\n");
            }
            1
        }
    }
}

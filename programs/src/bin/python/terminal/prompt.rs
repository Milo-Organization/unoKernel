//! Lets someone type code, and shows what comes out of it.

use crate::reading::compile::Mode;
use crate::reading::parse;
use crate::running::machine::Machine;
use crate::values::dict::SharedDict;
use alloc::string::String;
use uno::println;

/// Whether the rest of something is still missing. Blocks end with an empty line.
fn is_unfinished(source: &str) -> bool {
    match parse::parse(source) {
        Err(problem) => problem.is_unfinished && !source.ends_with("\n\n"),
        Ok(_) => {
            let mut lines = source.lines().filter(|line| !line.trim().is_empty());
            let first = lines.next().unwrap_or("");
            let last = lines.next_back().unwrap_or(first);
            let is_block = last.starts_with([' ', '\t'])
                || last.trim_end().ends_with(':')
                || first.starts_with('@')
                || (source.lines().count() == 1 && starts_block(first));
            is_block && !source.ends_with("\n\n")
        }
    }
}

/// `if x: y` on one line can still get an `else`.
fn starts_block(line: &str) -> bool {
    let word = line.split([' ', ':', '(']).next().unwrap_or("");
    matches!(
        word,
        "if" | "for" | "while" | "try" | "with" | "def" | "class"
    )
}

/// Returns the code for the end of the program.
pub fn run(machine: &Machine, globals: &SharedDict) -> u32 {
    println!("Python 3.15.0 on unoKernel");
    println!("Type help() for help, or exit() to leave.");
    let mut source = String::new();
    loop {
        let prompt = if source.is_empty() { ">>> " } else { "... " };
        let line = match machine.read_line(prompt) {
            Ok(Some(line)) => line,
            Ok(None) => return 0,
            Err(_) => {
                println!("KeyboardInterrupt");
                source.clear();
                continue;
            }
        };
        source.push_str(&line);
        source.push('\n');
        if source.trim().is_empty() {
            source.clear();
            continue;
        }
        if is_unfinished(&source) {
            continue;
        }
        let result = machine.execute(&source, "<stdin>", globals, None, Mode::Prompt);
        source.clear();
        if let Err(error) = result {
            if machine.is_error(&error, "SystemExit") {
                return crate::end(machine, &error);
            }
            machine.write(&machine.describe_error(&error));
        }
        machine.flush();
    }
}

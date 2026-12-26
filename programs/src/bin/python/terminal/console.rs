//! What someone types: whole lines, and Ctrl+C to stop a program.

use crate::running::machine::Machine;
use crate::values::value::Outcome;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;
use uno::{keys, print};

/// So many jumps back happen before someone looks at the keyboard again.
const PATIENCE: u32 = 20_000;
const END: char = '\u{4}';

#[derive(Default)]
pub struct Console {
    /// Keys that someone has typed while nobody asked.
    waiting: VecDeque<char>,
    history: Vec<String>,
    jumps: u32,
}

impl Machine {
    /// Raises an exception if someone has typed Ctrl+C.
    pub fn look_for_stop(&self) -> Outcome<()> {
        let mut console = self.console.borrow_mut();
        console.jumps += 1;
        if console.jumps < PATIENCE {
            return Ok(());
        }
        console.jumps = 0;
        drop(console);
        self.look_for_stop_now()
    }

    pub fn look_for_stop_now(&self) -> Outcome<()> {
        let mut console = self.console.borrow_mut();
        while let Some(key) = uno::read_key_within(0) {
            if key == keys::TYPED_STOP {
                console.waiting.clear();
                return Err(self.error_with("KeyboardInterrupt", Vec::new()));
            }
            console.waiting.push_back(key);
        }
        Ok(())
    }

    /// Lets someone type a line. The arrow keys work. There is no line after Ctrl+D or
    /// Ctrl+Z.
    pub fn read_line(&self, prompt: &str) -> Outcome<Option<String>> {
        self.flush();
        print!("{prompt}");
        let mut console = self.console.borrow_mut();
        let mut line: Vec<char> = Vec::new();
        let mut cursor = 0;
        let mut place = console.history.len();
        // Only the end of a line can change, so everything after the cursor has to be
        // shown again.
        let show_from = |old: usize, line: &[char], from: usize| {
            let mut text = String::new();
            text.extend(core::iter::repeat_n('\u{8}', old - from));
            text.extend(&line[from..]);
            print!("{text}");
        };
        loop {
            let (old, was) = (line.len(), cursor);
            let key = match console.waiting.pop_front() {
                Some(key) => key,
                None => uno::read_key(),
            };
            match key {
                '\n' => {
                    print!("\n");
                    let line: String = line.into_iter().collect();
                    let is_new = console.history.last().is_none_or(|last| *last != line);
                    if is_new && !line.trim().is_empty() {
                        console.history.push(line.clone());
                    }
                    return Ok(Some(line));
                }
                END | '\u{1a}' if line.is_empty() => {
                    print!("\n");
                    return Ok(None);
                }
                keys::TYPED_STOP => {
                    print!("\n");
                    return Err(self.error_with("KeyboardInterrupt", Vec::new()));
                }
                '\u{8}' if cursor > 0 => {
                    cursor -= 1;
                    line.remove(cursor);
                    show_from(old, &line, cursor);
                }
                '\t' => {
                    // To the next step, as wide as Python code is moved in.
                    let count = 4 - cursor % 4;
                    line.splice(cursor..cursor, core::iter::repeat_n(' ', count));
                    show_from(old, &line, cursor);
                    cursor += count;
                }
                keys::TYPED_DELETE if cursor < old => {
                    line.remove(cursor);
                    show_from(old, &line, cursor);
                }
                keys::TYPED_LEFT => cursor = cursor.saturating_sub(1),
                keys::TYPED_RIGHT => cursor = (cursor + 1).min(old),
                keys::TYPED_HOME => cursor = 0,
                keys::TYPED_END => cursor = old,
                keys::TYPED_UP | keys::TYPED_DOWN => {
                    place = if key == keys::TYPED_UP {
                        place.saturating_sub(1)
                    } else {
                        (place + 1).min(console.history.len())
                    };
                    let known = console.history.get(place);
                    line = known.map_or(Vec::new(), |line| line.chars().collect());
                    cursor = line.len();
                    show_from(old, &line, 0);
                }
                key if !key.is_control() && !('\u{F700}'..'\u{F800}').contains(&key) => {
                    line.insert(cursor, key);
                    show_from(old, &line, cursor);
                    cursor += 1;
                }
                _ => {}
            }
            if cursor < line.len() || old != line.len() || was != cursor {
                print!("{}", keys::cursor_back(line.len() - cursor));
            }
        }
    }
}

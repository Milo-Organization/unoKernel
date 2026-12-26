//! Text in the terminal, and keys that someone types there.

use crate::{FOREVER, abi, call, exit};
use core::fmt;

/// Shows text. `print!` and `println!` are easier to use.
pub struct Output;

impl fmt::Write for Output {
    fn write_str(&mut self, mut text: &str) -> fmt::Result {
        while !text.is_empty() {
            let (address, length) = (text.as_ptr() as u64, text.len() as u64);
            // SAFETY: the kernel only reads the text.
            let shown = unsafe { call(abi::WRITE, [address, length, 0, 0]) };
            text = text
                .get(shown.map_err(|_| fmt::Error)? as usize..)
                .unwrap_or("");
        }
        Ok(())
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        use ::core::fmt::Write;
        let _ = ::core::write!($crate::Output, $($arg)*);
    }};
}

#[macro_export]
macro_rules! println {
    () => { $crate::print!("\n") };
    ($($arg:tt)*) => { $crate::print!("{}\n", ::core::format_args!($($arg)*)) };
}

pub fn clear_screen() {
    // SAFETY: this takes no addresses.
    let _ = unsafe { call(abi::CLEAR, [0; 4]) };
}

/// Waits for a key. Backspace is `'\u{8}'` and Enter is `'\n'`. The program ends
/// if nobody can type anything any more, because its window is gone.
pub fn read_key() -> char {
    // SAFETY: this takes no addresses.
    let key = unsafe { call(abi::READ_KEY, [FOREVER, 0, 0, 0]) };
    match key.map(|key| char::from_u32(key as u32)) {
        Ok(key) => key.unwrap_or(char::REPLACEMENT_CHARACTER),
        Err(_) => exit(0),
    }
}

/// Waits for a key, but not longer than a number of milliseconds.
pub fn read_key_within(milliseconds: u64) -> Option<char> {
    // SAFETY: this takes no addresses.
    let key = unsafe { call(abi::READ_KEY, [milliseconds, 0, 0, 0]) }.ok()?;
    char::from_u32(key as u32)
}

/// Lets someone type a line, and shows it. Returns the part of the buffer that
/// it fills.
pub fn read_line(buffer: &mut [u8]) -> &str {
    let mut length = 0;
    loop {
        match read_key() {
            '\n' => break,
            '\u{8}' if length > 0 => {
                length -= 1;
                print!("\u{8}");
            }
            // Keyboards only type ASCII so far.
            key if (' '..='~').contains(&key) && length < buffer.len() => {
                buffer[length] = key as u8;
                length += 1;
                print!("{key}");
            }
            _ => {}
        }
    }
    println!();
    str::from_utf8(&buffer[..length]).unwrap_or("")
}

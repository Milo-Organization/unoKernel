//! What kind of characters a text has.

use super::is_raised;
use crate::values::value::Value;

pub(super) fn all(text: &str, fits: impl Fn(char) -> bool) -> Value {
    Value::Bool(!text.is_empty() && text.chars().all(fits))
}

/// Python counts a few more characters as space.
pub fn is_space(letter: char) -> bool {
    letter.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&letter)
}

pub(super) fn is_case(text: &str, own: fn(char) -> bool, other: fn(char) -> bool) -> Value {
    Value::Bool(text.chars().any(own) && !text.chars().any(other))
}

pub(super) fn is_title(text: &str) -> bool {
    let mut has_any = false;
    let mut before = false;
    for letter in text.chars() {
        if (letter.is_uppercase() && before) || (letter.is_lowercase() && !before) {
            return false;
        }
        before = letter.is_uppercase() || letter.is_lowercase();
        has_any |= before;
    }
    has_any
}

pub fn is_identifier(text: &str) -> bool {
    let is_first = |letter: char| letter == '_' || letter.is_alphabetic();
    text.starts_with(is_first)
        && text
            .chars()
            .all(|letter| is_first(letter) || letter.is_alphanumeric())
}

/// Digits of any alphabet. Rust has no list of them, but they come in rows of ten.
pub fn is_digit(letter: char) -> bool {
    letter.is_ascii_digit()
        || is_raised(letter)
        || (letter.is_numeric() && digit_of(letter).is_some())
}

/// What a digit of another alphabet stands for.
pub fn digit_of(letter: char) -> Option<u32> {
    const ROWS: &[u32] = &[
        0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
        0xE50, 0xED0, 0xF20, 0x1040, 0x17E0, 0x1810, 0xFF10,
    ];
    let code = letter as u32;
    ROWS.iter()
        .find(|&&row| (row..row + 10).contains(&code))
        .map(|row| code - row)
}

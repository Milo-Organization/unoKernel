//! Breaks a text into lines that fit.

use crate::graphics::text::{self, Style};

/// The lines of a text that are not wider than `width`. They break at spaces,
/// and in the middle of words that do not fit on a line of their own.
pub fn wrapped(style: Style, text: &str, width: i32) -> impl Iterator<Item = &str> {
    let mut rest = text.trim();
    core::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        // Where the line ends if it has to, and where it would be nicer.
        let (mut end, mut space) = (0, None);
        for (at, character) in rest.char_indices() {
            if character == '\n' {
                space = Some(at);
                end = at;
                break;
            }
            let next = at + character.len_utf8();
            if text::width(style, &rest[..next]) > width && end > 0 {
                break;
            }
            if character == ' ' {
                space = Some(at);
            }
            end = next;
        }
        let cut = if end < rest.len() {
            space.filter(|&at| at > 0).unwrap_or(end)
        } else {
            end
        };
        let (line, after) = rest.split_at(cut);
        rest = after.trim_start();
        Some(line.trim_end())
    })
}

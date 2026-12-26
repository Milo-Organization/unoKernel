//! The text that the program in the terminal has written, and which part of it
//! is in the window.

use alloc::collections::VecDeque;
use alloc::vec::Vec;
use uno::{keys, text};

/// How many lines to remember.
const MAX_LINES: usize = 3000;
/// What comes after a character that is as wide as two.
pub const REST: char = '\0';
/// A line without an end should not use up all memory.
const LONGEST_LINE: usize = 4096;

pub struct Lines {
    lines: VecDeque<Vec<char>>,
    /// Bytes of a character that has not arrived as a whole.
    rest: Vec<u8>,
    /// How many rows someone has gone up.
    pub scrolled: usize,
    /// How far the cursor is from the end.
    cursor_back: usize,
}

impl Lines {
    pub fn new() -> Self {
        Self {
            lines: VecDeque::from([Vec::new()]),
            rest: Vec::new(),
            scrolled: 0,
            cursor_back: 0,
        }
    }

    pub fn write(&mut self, data: &[u8]) {
        self.rest.extend_from_slice(data);
        let rest = core::mem::take(&mut self.rest);
        let mut done = 0;
        for chunk in rest.utf8_chunks() {
            chunk.valid().chars().for_each(|c| self.put(c));
            done += chunk.valid().len();
            let invalid = chunk.invalid();
            // The end can be there with the next part.
            let is_cut = done + invalid.len() == rest.len()
                && str::from_utf8(invalid).is_err_and(|error| error.error_len().is_none());
            if !invalid.is_empty() {
                if is_cut {
                    self.rest = invalid.to_vec();
                } else {
                    self.put(char::REPLACEMENT_CHARACTER);
                }
            }
            done += invalid.len();
        }
    }

    fn put(&mut self, character: char) {
        let distance = keys::cursor_distance(character);
        self.cursor_back = distance.unwrap_or(0);
        if distance.is_some() {
            return;
        }
        let Some(line) = self.lines.back_mut() else {
            return;
        };
        match character {
            '\n' => self.lines.push_back(Vec::new()),
            '\u{8}' => {
                if line.pop() == Some(REST) {
                    line.pop();
                }
            }
            '\r' => line.clear(),
            '\t' => line.resize((line.len() / 8 + 1) * 8, ' '),
            '\u{C}' => {
                self.lines.clear();
                self.lines.push_back(Vec::new());
            }
            _ if character.is_control() => {}
            _ => {
                line.push(character);
                if text::columns(character) == 2 {
                    line.push(REST);
                }
                if line.len() >= LONGEST_LINE {
                    self.lines.push_back(Vec::new());
                }
            }
        }
        if self.lines.len() > MAX_LINES {
            self.lines.pop_front();
        }
    }

    /// The rows in a window of this size. Long lines use more than one. This
    /// also keeps `scrolled` within what there is.
    pub fn visible(&mut self, columns: usize, rows: usize) -> Vec<&[char]> {
        let (columns, rows) = (columns.max(1), rows.max(1));
        let count = |line: &Vec<char>| line.len().div_ceil(columns).max(1);
        // The cursor needs a place as well, after the last character.
        let mut all: usize = self.lines.iter().map(count).sum();
        let is_full = |line: &Vec<char>| !line.is_empty() && line.len().is_multiple_of(columns);
        let has_extra = self.lines.back().is_some_and(is_full);
        all += usize::from(has_extra);
        self.scrolled = self.scrolled.min(all.saturating_sub(rows));
        let first = all.saturating_sub(rows + self.scrolled);

        let mut result: Vec<&[char]> = Vec::with_capacity(rows);
        let mut place = 0;
        for line in &self.lines {
            let next = place + count(line);
            if next > first {
                for i in place.max(first)..next {
                    let start = (i - place) * columns;
                    result.push(&line[start..line.len().min(start + columns)]);
                }
            }
            place = next;
            if result.len() >= rows {
                break;
            }
        }
        if has_extra {
            result.push(&[]);
        }
        result.truncate(rows);
        result
    }

    /// The row and column of the cursor, in what `visible` returned. It is some
    /// characters before the end of the last row.
    pub fn cursor(&self, visible: &[&[char]], columns: usize) -> (usize, usize) {
        let mut row = visible.len().saturating_sub(1);
        let mut column = visible.last().map_or(0, |last| last.len());
        let mut back = self.cursor_back;
        while back > column && row > 0 {
            back -= column;
            row -= 1;
            column = columns;
        }
        (row, column.saturating_sub(back))
    }
}

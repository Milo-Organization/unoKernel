//! The text that is being edited, with its cursor and the marked part.

use alloc::string::String;
use alloc::vec::Vec;
use uno::keys;

/// A line, and a character in it.
pub type Place = (usize, usize);

pub struct Buffer {
    /// There is always at least one.
    pub lines: Vec<Vec<char>>,
    pub cursor: Place,
    /// Where the marked part starts. It ends at the cursor.
    pub anchor: Option<Place>,
    /// The first line and column in the window.
    pub first: Place,
    pub is_changed: bool,
}

fn lines_of(text: &str) -> Vec<Vec<char>> {
    text.split('\n')
        .map(|line| line.chars().collect())
        .collect()
}

impl Buffer {
    pub fn new(text: &str) -> Self {
        Self {
            lines: lines_of(text),
            cursor: (0, 0),
            anchor: None,
            first: (0, 0),
            is_changed: false,
        }
    }

    /// All of it, as it goes into a file.
    pub fn text(&self) -> String {
        let mut text = String::new();
        for (number, line) in self.lines.iter().enumerate() {
            if number > 0 {
                text.push('\n');
            }
            text.extend(line);
        }
        text
    }

    /// The marked part, from its start to its end.
    pub fn marked(&self) -> Option<(Place, Place)> {
        let anchor = self.anchor.filter(|&anchor| anchor != self.cursor)?;
        Some((anchor.min(self.cursor), anchor.max(self.cursor)))
    }

    pub fn marked_text(&self) -> String {
        let Some((start, end)) = self.marked() else {
            return String::new();
        };
        let mut text = String::new();
        for (number, line) in self.lines.iter().enumerate().take(end.0 + 1).skip(start.0) {
            let from = if number == start.0 { start.1 } else { 0 };
            let to = if number == end.0 { end.1 } else { line.len() };
            text.extend(&line[from..to]);
            if number < end.0 {
                text.push('\n');
            }
        }
        text
    }

    pub fn mark_all(&mut self) {
        let last = self.lines.len() - 1;
        self.anchor = Some((0, 0));
        self.cursor = (last, self.lines[last].len());
    }

    /// Returns whether something was marked.
    pub fn remove_marked(&mut self) -> bool {
        let Some((start, end)) = self.marked() else {
            self.anchor = None;
            return false;
        };
        let rest = self.lines[end.0].split_off(end.1);
        self.lines.drain(start.0 + 1..=end.0);
        self.lines[start.0].truncate(start.1);
        self.lines[start.0].extend(rest);
        self.cursor = start;
        self.anchor = None;
        self.is_changed = true;
        true
    }

    /// Puts text where the cursor is, in place of what is marked.
    pub fn insert(&mut self, text: &str) {
        self.remove_marked();
        let (line, column) = self.cursor;
        let rest = self.lines[line].split_off(column);
        let mut new = lines_of(text).into_iter();
        self.lines[line].extend(new.next().unwrap_or_default());
        let new: Vec<_> = new.collect();
        let last = line + new.len();
        self.lines.splice(line + 1..line + 1, new);
        self.cursor = (last, self.lines[last].len());
        self.lines[last].extend(rest);
        self.is_changed = true;
    }

    /// Backspace and Delete, if nothing is marked.
    pub fn remove_next_to_cursor(&mut self, is_before: bool) {
        let (mut line, mut column) = self.cursor;
        if is_before {
            (line, column) = match (line, column) {
                (0, 0) => return,
                (_, 0) => (line - 1, self.lines[line - 1].len()),
                _ => (line, column - 1),
            };
        }
        if column < self.lines[line].len() {
            self.lines[line].remove(column);
        } else if line + 1 < self.lines.len() {
            let next = self.lines.remove(line + 1);
            self.lines[line].extend(next);
        } else {
            return;
        }
        self.cursor = (line, column);
        self.is_changed = true;
    }

    /// Moves the cursor for a key, if it is one for that. `page` is how many
    /// lines Page Up and Page Down go. With `is_marking`, the marked part grows.
    pub fn go(&mut self, key: u16, page: usize, is_marking: bool) -> bool {
        let (line, column) = self.cursor;
        let last = self.lines.len() - 1;
        let to_line = |number: usize| (number, column.min(self.lines[number].len()));
        let target = match key {
            keys::LEFT if column > 0 => (line, column - 1),
            keys::LEFT if line > 0 => (line - 1, self.lines[line - 1].len()),
            keys::RIGHT if column < self.lines[line].len() => (line, column + 1),
            keys::RIGHT if line < last => (line + 1, 0),
            keys::LEFT | keys::RIGHT => self.cursor,
            keys::UP => to_line(line.saturating_sub(1)),
            keys::DOWN => to_line((line + 1).min(last)),
            keys::PAGE_UP => to_line(line.saturating_sub(page)),
            keys::PAGE_DOWN => to_line((line + page).min(last)),
            keys::HOME => (line, 0),
            keys::END => (line, self.lines[line].len()),
            _ => return false,
        };
        self.anchor = is_marking.then(|| self.anchor.unwrap_or(self.cursor));
        self.cursor = target;
        true
    }

    /// Scrolls so that the cursor is in a window of so many rows and columns.
    pub fn show_cursor(&mut self, rows: usize, columns: usize) {
        let (line, column) = self.cursor;
        self.first.0 = self.first.0.min(line).max((line + 1).saturating_sub(rows));
        self.first.1 = self
            .first
            .1
            .min(column)
            .max((column + 1).saturating_sub(columns));
        // Some characters are wider than others.
        let line = &self.lines[line];
        let width = |first: usize| -> usize {
            let before = line.iter().take(column).skip(first);
            before.map(|&character| uno::text::columns(character)).sum()
        };
        while self.first.1 < column && width(self.first.1) >= columns {
            self.first.1 += 1;
        }
    }
}

//! One line that someone can type.

use super::{Ui, clamped};
use crate::graphics::drawing::{Area, Canvas};
use crate::graphics::text::{self, Style};
use crate::interface::keys;
use crate::interface::screen::KeyEvent;

pub const FIELD_HEIGHT: i32 = 48;

const SIDE: i32 = 16;
/// The distance from one dot of a password to the next.
const DOT: i32 = 12;

/// One line that someone can type.
#[derive(Clone)]
pub struct TextField {
    text: [char; Self::MOST],
    length: usize,
    cursor: usize,
    /// Shows dots, for passwords.
    pub is_secret: bool,
}

impl Default for TextField {
    fn default() -> Self {
        Self::new("")
    }
}

/// The first characters of a text, as bytes that the fonts can read.
struct Line {
    bytes: [u8; TextField::MOST * 4],
    length: usize,
}

impl Line {
    fn new(characters: &[char]) -> Self {
        let mut line = Self {
            bytes: [0; TextField::MOST * 4],
            length: 0,
        };
        for &character in characters.iter().take(TextField::MOST) {
            line.length += character.encode_utf8(&mut line.bytes[line.length..]).len();
        }
        line
    }

    fn text(&self) -> &str {
        str::from_utf8(&self.bytes[..self.length]).unwrap_or("")
    }
}

impl TextField {
    pub const MOST: usize = 200;

    pub fn new(text: &str) -> Self {
        let mut field = Self {
            text: ['\0'; Self::MOST],
            length: 0,
            cursor: 0,
            is_secret: false,
        };
        text.chars().for_each(|character| field.insert(character));
        field
    }

    /// An empty one for a password.
    pub fn secret() -> Self {
        Self {
            is_secret: true,
            ..Self::new("")
        }
    }

    pub fn text(&self) -> impl Iterator<Item = char> {
        self.text[..self.length].iter().copied()
    }

    pub fn insert(&mut self, character: char) {
        if self.length < Self::MOST && !character.is_control() {
            let end = self.length;
            self.text.copy_within(self.cursor..end, self.cursor + 1);
            self.text[self.cursor] = character;
            self.length += 1;
            self.cursor += 1;
        }
    }

    fn remove(&mut self, place: usize) {
        if place < self.length {
            self.text.copy_within(place + 1..self.length, place);
            self.length -= 1;
        }
    }

    /// Does what a key is for. Enter and Escape are up to the program.
    pub fn press(&mut self, key: KeyEvent) {
        if !key.is_pressed || key.held & (KeyEvent::CONTROL | KeyEvent::ALT) != 0 {
            return;
        }
        match key.code {
            keys::LEFT => self.cursor = self.cursor.saturating_sub(1),
            keys::RIGHT => self.cursor = (self.cursor + 1).min(self.length),
            keys::HOME => self.cursor = 0,
            keys::END => self.cursor = self.length,
            keys::DELETE => self.remove(self.cursor),
            keys::BACKSPACE if self.cursor > 0 => {
                self.cursor -= 1;
                self.remove(self.cursor);
            }
            _ => self.insert(key.character),
        }
    }

    /// How far from the start of the text a character is.
    fn along(&self, place: usize) -> i32 {
        if self.is_secret {
            return DOT * place as i32;
        }
        let line = Line::new(&self.text[..self.length]);
        text::cursor(Style::BODY, line.text(), place)
    }

    /// How far the text has to move to the left, so that the cursor is seen.
    fn moved(&self, area: Area) -> i32 {
        let room = area.width.saturating_sub(2 * SIDE + 2);
        self.along(self.cursor).saturating_sub(room).max(0)
    }

    /// Puts the cursor where someone clicked into the field.
    pub fn click(&mut self, area: Area, x: i32) {
        let target = x
            .saturating_sub(area.x.saturating_add(SIDE))
            .saturating_add(self.moved(area));
        let mut best = 0;
        for place in 0..=self.length {
            if self.along(place).abs_diff(target) < self.along(best).abs_diff(target) {
                best = place;
            }
        }
        self.cursor = best;
    }

    /// The area is usually `FIELD_HEIGHT` high. With focus it has a ring and a
    /// cursor.
    pub fn draw_in(&self, canvas: &mut Canvas, ui: &Ui, area: Area, has_focus: bool) {
        let area = clamped(area);
        if canvas.visible(&area).is_empty() {
            return;
        }
        let scheme = &ui.scheme;
        canvas.round(area, 16, scheme.container_highest, 256);
        if has_focus {
            canvas.round_line(area, 16, 2, scheme.primary, 256);
        }
        let clip = canvas.clip;
        let inside = Area::new(
            area.x.saturating_add(SIDE - 1),
            area.y,
            area.width.saturating_sub(2 * SIDE - 2),
            area.height,
        );
        canvas.clip = clip.overlap(&inside);
        let start = inside.x.saturating_add(1) - self.moved(area);
        let line_height = Style::BODY.line_height();
        let y = area.y.saturating_add((area.height - line_height) / 2);
        if self.is_secret {
            let middle = area.y.saturating_add(area.height / 2);
            for place in 0..self.length as i32 {
                let x = start.saturating_add(place * DOT + DOT / 2);
                canvas.circle(x, middle, 4, scheme.on_surface, 256);
            }
        } else {
            let line = Line::new(&self.text[..self.length]);
            canvas.write(start, y, Style::BODY, line.text(), scheme.on_surface);
        }
        if has_focus {
            let x = start.saturating_add(self.along(self.cursor));
            let cursor = Area::new(x, y - 1, 2, line_height + 2);
            canvas.round(cursor, 1, scheme.primary, 256);
        }
        canvas.clip = clip;
    }

    /// A field for programs that have no `Ui`, with the default look.
    pub fn draw(&self, canvas: &mut Canvas, area: Area) {
        self.draw_in(canvas, &Ui::default(), area, true);
    }
}

//! The pointer of the mouse, and the line where text goes.

use super::{Console, FOREGROUND, LINE_HEIGHT, MARGIN};
use uno_shared::font;

/// What shows where the mouse is. `X` is dark and `o` is light.
pub(super) const POINTER: [&[u8; 8]; 12] = [
    b"X.......",
    b"XX......",
    b"XoX.....",
    b"XooX....",
    b"XoooX...",
    b"XooooX..",
    b"XoooooX.",
    b"XooooooX",
    b"XoooXXXX",
    b"XoXooX..",
    b"XX.XooX.",
    b"....XXX.",
];

impl Console {
    /// Shows where the mouse is, until the next text appears.
    pub fn show_pointer(&mut self, x: usize, y: usize) {
        if self.is_hidden() {
            return;
        }
        self.hide_pointer();
        self.pointer = Some((x, y));
        let format = self.canvas.framebuffer.format;
        self.paint_pointer(|_, _, is_light| {
            format.pack(if is_light { FOREGROUND } else { [0; 3] })
        });
        crate::cpu::flush_writes();
    }

    pub(super) fn hide_pointer(&mut self) {
        let console = &*self;
        console.paint_pointer(|x, y, _| {
            let logo = console.logo;
            if let Some(color) =
                logo.and_then(|(logo, gone)| logo.pixel(&console.canvas, gone, x, y))
            {
                color
            } else if console.is_lit(x, y) {
                console.canvas.foreground
            } else {
                console.canvas.background
            }
        });
        self.pointer = None;
    }

    /// Paints every pixel that the pointer covers. `color` gets its place, and
    /// whether that part of the pointer is light.
    pub(super) fn paint_pointer(&self, color: impl Fn(usize, usize, bool) -> u32) {
        let Some((left, top)) = self.pointer else {
            return;
        };
        let scale = self.canvas.scale;
        for (row, shape) in POINTER.iter().enumerate() {
            for (column, &part) in shape.iter().enumerate().filter(|(_, part)| **part != b'.') {
                for y in (top + row * scale..).take(scale) {
                    for x in (left + column * scale..).take(scale) {
                        self.canvas.paint(x, y, color(x, y, part == b'o'));
                    }
                }
            }
        }
    }

    /// Is this pixel part of a character or the cursor?
    pub(super) fn is_lit(&self, x: usize, y: usize) -> bool {
        let scale = self.canvas.scale;
        let (Some(x), Some(y)) = (
            (x / scale).checked_sub(MARGIN),
            (y / scale).checked_sub(MARGIN),
        ) else {
            return false;
        };
        let (column, row, line) = (x / font::SIZE, y / LINE_HEIGHT, y % LINE_HEIGHT);
        if column >= self.canvas.columns || row >= self.canvas.rows {
            return false;
        }
        if line >= font::SIZE {
            return line == font::SIZE && self.cursor == Some((column, row));
        }
        font::glyph(self.cells[row][column])[line] & (0x80 >> (x % font::SIZE)) != 0
    }

    /// Shows or hides a line below the place of the next character.
    pub fn show_cursor(&mut self, visible: bool) {
        if visible == self.cursor.is_some()
            || self.canvas.columns == 0
            || self.canvas.rows == 0
            || self.is_hidden()
        {
            return;
        }
        if visible {
            // The cursor cannot wait for the next character like the text does.
            if self.row == self.canvas.rows {
                self.hide_pointer();
                self.scroll();
                self.row -= 1;
            }
            let column = self.column.min(self.canvas.columns - 1);
            self.canvas
                .underline(column, self.row, self.canvas.foreground);
            self.cursor = Some((column, self.row));
        } else if let Some((column, row)) = self.cursor.take() {
            self.canvas.underline(column, row, self.canvas.background);
        }
        // It could have been in the way.
        if let Some((x, y)) = self.pointer {
            self.show_pointer(x, y);
        }
        crate::cpu::flush_writes();
    }
}

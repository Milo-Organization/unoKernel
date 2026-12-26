//! The screen after the kernel has crashed.

use super::{Canvas, Framebuffer, font_code};
use core::fmt;

/// Shows a crash message when the console cannot, because the crash happened
/// while it was drawing. It keeps no copy of the text, so it needs little stack
/// and depends on nothing the console may have left half done.
pub struct PanicScreen {
    pub(super) canvas: Canvas,
    pub(super) column: usize,
    pub(super) row: usize,
    pub(super) started: bool,
}

impl PanicScreen {
    /// Draws nothing until it is written to.
    ///
    /// # Safety
    /// `framebuffer` must describe mapped screen memory. By the time this is
    /// written to, nothing else may be drawing any more.
    pub unsafe fn new(framebuffer: Framebuffer) -> Self {
        Self {
            // SAFETY: the caller makes the same promise.
            canvas: unsafe { Canvas::new(framebuffer) },
            column: 0,
            row: 0,
            started: false,
        }
    }

    pub(super) fn new_line(&mut self) {
        self.column = 0;
        self.row += 1;
    }
}

impl fmt::Write for PanicScreen {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let Canvas { columns, rows, .. } = self.canvas;
        if columns == 0 || rows == 0 {
            return Ok(());
        }
        if !self.started {
            self.started = true;
            self.canvas.clear();
        }
        for character in text.chars() {
            if character == '\n' {
                self.new_line();
                continue;
            }
            if self.column == columns {
                self.new_line();
            }
            // The start of the message matters most, so keep it and drop
            // whatever does not fit.
            if self.row >= rows {
                break;
            }
            self.canvas
                .replace(self.column, self.row, b' ', font_code(character));
            self.column += 1;
        }
        crate::cpu::flush_writes();
        Ok(())
    }
}

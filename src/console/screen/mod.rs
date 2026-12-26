//! Text on the screen.

mod canvas;
mod panic;
mod pointer;
mod test;
use canvas::Canvas;
pub use canvas::{Framebuffer, PixelFormat};
pub use panic::PanicScreen;
pub use test::self_test;

use uno_shared::font;
mod logo;
mod splash;

use crate::drivers::pci::SharedMemory;
use logo::Logo;
use splash::Splash;

use core::{fmt, mem, mem::size_of};

const BACKGROUND: [u8; 3] = [0x10, 0x14, 0x1c];
const FOREGROUND: [u8; 3] = [0xd8, 0xde, 0xe6];

/// The most text we keep track of. Larger screens get larger letters, so this
/// covers ordinary shapes; on very wide or tall ones the rest stays empty.
const MAX_COLUMNS: usize = 160;
const MAX_ROWS: usize = 80;

/// Sizes in font pixels, before scaling.
const LINE_HEIGHT: usize = font::SIZE + 2;
const MARGIN: usize = 4;

const TAB_WIDTH: usize = 4;

pub struct Console {
    canvas: Canvas,
    /// Where the next character goes. Either can be one past the end: moving
    /// on waits for that character, so the last line of the screen is not
    /// wasted on an empty one.
    column: usize,
    row: usize,
    /// Where the cursor is drawn, if it is.
    cursor: Option<(usize, usize)>,
    /// Where the mouse is, if it is shown.
    pointer: Option<(usize, usize)>,
    /// What is on the screen. Reading screen memory back is very slow, so
    /// scrolling works from this copy.
    cells: [[u8; MAX_COLUMNS]; MAX_ROWS],
    /// The picture above the text, and how many rows of it have scrolled away.
    logo: Option<(&'static Logo, usize)>,
    /// While this covers the screen, text is only remembered.
    splash: Option<Splash>,
    /// A program draws on the screen, which has the same effect.
    is_covered: bool,
}

impl Console {
    /// Clears the screen and starts at the top left.
    ///
    /// # Safety
    /// `framebuffer` must describe mapped screen memory. Nothing else may write
    /// to it, except for a `PanicScreen` once this console is out of use.
    pub unsafe fn new(framebuffer: Framebuffer) -> Self {
        // SAFETY: the caller makes the same promise.
        let canvas = unsafe { Canvas::new(framebuffer) };
        canvas.clear();
        Self {
            canvas,
            column: 0,
            row: 0,
            cursor: None,
            pointer: None,
            cells: [[b' '; MAX_COLUMNS]; MAX_ROWS],
            logo: None,
            splash: None,
            is_covered: false,
        }
    }

    /// Is there something else on the screen than text?
    fn is_hidden(&self) -> bool {
        self.splash.is_some() || self.is_covered
    }

    /// Lets a program draw on the screen, until `uncover`.
    pub fn cover(&mut self) {
        self.end_splash();
        if !self.is_covered {
            self.hide_pointer();
            self.is_covered = true;
        }
    }

    pub fn uncover(&mut self) {
        if mem::take(&mut self.is_covered) {
            self.repaint();
        }
    }

    /// Draws a part of a row. The pixels have red in bits 16 to 23, then green,
    /// and then blue. What is off the screen gets left out.
    pub fn draw_row(&self, x: usize, y: usize, pixels: &[u32]) {
        let screen = self.canvas.framebuffer;
        let width = screen.width.min(screen.stride);
        if x >= width || y >= screen.height {
            return;
        }
        let pixels = &pixels[..pixels.len().min(width - x)];
        // SAFETY: all of these pixels are on the screen, and `new` was promised
        // that it is mapped and ours.
        unsafe {
            let to = screen.base.add(y * screen.stride + x);
            match screen.format {
                // This is what the pixels look like already.
                PixelFormat::Bgr => {
                    core::ptr::copy_nonoverlapping(pixels.as_ptr(), to, pixels.len());
                }
                PixelFormat::Rgb => {
                    for (i, pixel) in pixels.iter().enumerate() {
                        to.add(i).write_volatile(pixel.swap_bytes() >> 8);
                    }
                }
            }
        }
    }

    /// The size of the screen memory.
    pub fn bytes(&self) -> usize {
        self.canvas.framebuffer.bytes()
    }

    /// Makes everything black, and keeps what is there. `saved` needs as many
    /// bytes as the screen.
    pub fn darken(&self, saved: &SharedMemory) {
        let screen = self.canvas.framebuffer;
        for place in 0..screen.bytes() / size_of::<u32>() {
            // SAFETY: this is on the screen, and `new` was promised that it is
            // mapped and ours.
            unsafe {
                let pixel = screen.base.add(place);
                saved.write(place * size_of::<u32>(), pixel.read_volatile());
                pixel.write_volatile(0);
            }
        }
        crate::cpu::flush_writes();
    }

    /// Shows what `darken` has kept.
    pub fn brighten(&self, saved: &SharedMemory) {
        let screen = self.canvas.framebuffer;
        for place in 0..screen.bytes() / size_of::<u32>() {
            let pixel: u32 = saved.read(place * size_of::<u32>());
            // SAFETY: as above.
            unsafe { screen.base.add(place).write_volatile(pixel) };
        }
        crate::cpu::flush_writes();
    }

    /// Covers the screen with a picture and a loading bar, until `end_splash`.
    /// The text gets a small version of the picture above it.
    pub fn show_splash(&mut self, picture: &[u8]) -> Result<(), &'static str> {
        self.clear();
        // The bar would be left without anything above it.
        let (logo, bottom) = logo::draw(&self.canvas, picture)?;
        if logo.fits(&self.canvas) {
            self.logo = Some((logo, 0));
            self.row = logo::ROWS;
        }
        self.splash = Some(Splash::new(&self.canvas, bottom));
        self.move_bar(0);
        Ok(())
    }

    /// Moves the loading bar to where it should be at this time.
    pub fn move_bar(&mut self, milliseconds: u64) {
        if let Some(splash) = &mut self.splash {
            splash.draw(&self.canvas, milliseconds);
            crate::cpu::flush_writes();
        }
    }

    /// Shows all text that came in the meantime.
    pub fn end_splash(&mut self) {
        if self.splash.take().is_some() {
            self.repaint();
        }
    }

    fn repaint(&mut self) {
        self.canvas.clear();
        if let Some((logo, gone)) = self.logo {
            logo.draw(&self.canvas, gone);
        }
        for (row, cells) in self.cells.iter().enumerate().take(self.canvas.rows) {
            for (column, &character) in cells.iter().enumerate().take(self.canvas.columns) {
                self.canvas.replace(column, row, b' ', character);
            }
        }
        self.cursor = None;
        crate::cpu::flush_writes();
    }

    fn set_cell(&mut self, column: usize, row: usize, character: u8) {
        let old = mem::replace(&mut self.cells[row][column], character);
        if old != character && !self.is_hidden() {
            self.canvas.replace(column, row, old, character);
        }
    }

    /// Removes everything and starts at the top again.
    pub fn clear(&mut self) {
        if !self.is_covered {
            self.canvas.clear();
        }
        self.cells = [[b' '; MAX_COLUMNS]; MAX_ROWS];
        (self.column, self.row) = (0, 0);
        (self.cursor, self.pointer) = (None, None);
        (self.logo, self.splash) = (None, None);
        crate::cpu::flush_writes();
    }

    /// Goes back one character and removes it.
    fn erase(&mut self) {
        if self.column > 0 {
            self.column -= 1;
        } else if self.row > 0 {
            self.row -= 1;
            self.column = self.canvas.columns - 1;
        } else {
            return;
        }
        self.set_cell(self.column, self.row, b' ');
    }

    fn put(&mut self, character: u8) {
        if self.column == self.canvas.columns {
            self.new_line();
        }
        if self.row == self.canvas.rows {
            self.scroll();
            self.row -= 1;
        }
        self.set_cell(self.column, self.row, character);
        self.column += 1;
    }

    fn new_line(&mut self) {
        self.column = 0;
        if self.row == self.canvas.rows {
            self.scroll();
        } else {
            self.row += 1;
        }
    }

    fn scroll(&mut self) {
        if let Some((logo, gone)) = self.logo {
            let gone = gone + 1;
            if !self.is_hidden() {
                logo.draw(&self.canvas, gone);
            }
            self.logo = (gone < logo::ROWS).then_some((logo, gone));
        }
        for row in 0..self.canvas.rows {
            for column in 0..self.canvas.columns {
                let below = if row + 1 < self.canvas.rows {
                    self.cells[row + 1][column]
                } else {
                    b' '
                };
                self.set_cell(column, row, below);
            }
        }
    }
}

/// Anything that is not ASCII becomes a code the font does not have, which
/// shows as a box.
fn font_code(character: char) -> u8 {
    match character {
        '▀' => font::UPPER_HALF,
        '▄' => font::LOWER_HALF,
        '█' => font::FULL,
        '\u{80}'.. => u8::MAX,
        _ => character as u8,
    }
}

impl fmt::Write for Console {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if self.canvas.columns == 0 || self.canvas.rows == 0 {
            return Ok(());
        }
        self.hide_pointer();
        self.show_cursor(false);
        for character in text.chars() {
            match character {
                '\n' => self.new_line(),
                '\u{8}' => self.erase(),
                '\r' => self.column = 0,
                '\t' => {
                    self.put(b' ');
                    while !self.column.is_multiple_of(TAB_WIDTH)
                        && self.column < self.canvas.columns
                    {
                        self.put(b' ');
                    }
                }
                _ => self.put(font_code(character)),
            }
        }
        crate::cpu::flush_writes();
        Ok(())
    }
}

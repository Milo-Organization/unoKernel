//! Text on the screen.

mod font;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    /// Red in the lowest byte.
    Rgb,
    /// Blue in the lowest byte.
    Bgr,
}

impl PixelFormat {
    fn pack(self, [red, green, blue]: [u8; 3]) -> u32 {
        match self {
            Self::Rgb => u32::from_le_bytes([red, green, blue, 0]),
            Self::Bgr => u32::from_le_bytes([blue, green, red, 0]),
        }
    }
}

/// Screen memory, one `u32` per pixel. `stride` is the pixels per row in
/// memory, which can be more than `width`.
#[derive(Clone, Copy, Debug)]
pub struct Framebuffer {
    pub base: *mut u32,
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub format: PixelFormat,
}

impl Framebuffer {
    /// The size of the screen memory.
    pub fn bytes(&self) -> usize {
        self.stride * self.height * size_of::<u32>()
    }
}

// SAFETY: this only describes the memory. Writing to it is unsafe, and whoever
// does so has to make sure that nothing else is drawing.
unsafe impl Send for Framebuffer {}
unsafe impl Sync for Framebuffer {}

/// How text is laid out and painted on a framebuffer.
#[derive(Clone, Copy)]
struct Canvas {
    framebuffer: Framebuffer,
    foreground: u32,
    background: u32,
    /// Screen pixels per font pixel, in both directions.
    scale: usize,
    /// How much text fits. Never more than the maximum above, and zero if the
    /// screen is too small for a single character.
    columns: usize,
    rows: usize,
}

impl Canvas {
    /// # Safety
    /// `framebuffer` must describe mapped screen memory, and nothing else may
    /// draw on it at the same time as this canvas.
    unsafe fn new(framebuffer: Framebuffer) -> Self {
        let Framebuffer {
            width,
            height,
            format,
            ..
        } = framebuffer;
        let scale = if width < 640 || height < 400 {
            1
        } else {
            (width / 960).min(height / 540).max(2)
        };
        let fit = |pixels: usize, cell: usize| pixels.saturating_sub(2 * MARGIN * scale) / cell;
        Self {
            framebuffer,
            foreground: format.pack(FOREGROUND),
            background: format.pack(BACKGROUND),
            scale,
            columns: fit(width, font::SIZE * scale).min(MAX_COLUMNS),
            rows: fit(height, LINE_HEIGHT * scale).min(MAX_ROWS),
        }
    }

    fn clear(&self) {
        let Framebuffer { width, height, .. } = self.framebuffer;
        self.fill(0, 0, width, height, self.background);
    }

    /// Paints a rectangle, leaving out any part that is off the screen.
    fn fill(&self, left: usize, top: usize, width: usize, height: usize, color: u32) {
        let screen = self.framebuffer;
        // A row wider than the stride would run past the end of the last one.
        let right = (left + width).min(screen.width).min(screen.stride);
        let bottom = (top + height).min(screen.height);
        for y in top..bottom {
            for x in left..right {
                // SAFETY: x and y are on the screen, and `new` was promised
                // that all of it is mapped and ours.
                unsafe { screen.base.add(y * screen.stride + x).write_volatile(color) };
            }
        }
    }

    /// Draws a line below a character, in the gap between the rows of text.
    fn underline(&self, column: usize, row: usize, color: u32) {
        let scale = self.scale;
        let left = (MARGIN + column * font::SIZE) * scale;
        let top = (MARGIN + row * LINE_HEIGHT + font::SIZE) * scale;
        self.fill(left, top, font::SIZE * scale, scale, color);
    }

    /// Turns one character into another, painting only the pixels that differ.
    fn replace(&self, column: usize, row: usize, old: u8, new: u8) {
        let scale = self.scale;
        let left = (MARGIN + column * font::SIZE) * scale;
        let top = (MARGIN + row * LINE_HEIGHT) * scale;
        for (y, (old, new)) in font::glyph(old).iter().zip(font::glyph(new)).enumerate() {
            for x in 0..font::SIZE {
                let bit = 0x80 >> x;
                if (old ^ new) & bit != 0 {
                    let lit = new & bit != 0;
                    let color = if lit {
                        self.foreground
                    } else {
                        self.background
                    };
                    self.fill(left + x * scale, top + y * scale, scale, scale, color);
                }
            }
        }
    }
}

pub struct Console {
    canvas: Canvas,
    /// Where the next character goes. Either can be one past the end: moving
    /// on waits for that character, so the last line of the screen is not
    /// wasted on an empty one.
    column: usize,
    row: usize,
    /// Where the cursor is drawn, if it is.
    cursor: Option<(usize, usize)>,
    /// What is on the screen. Reading screen memory back is very slow, so
    /// scrolling works from this copy.
    cells: [[u8; MAX_COLUMNS]; MAX_ROWS],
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
            cells: [[b' '; MAX_COLUMNS]; MAX_ROWS],
        }
    }

    fn set_cell(&mut self, column: usize, row: usize, character: u8) {
        let old = mem::replace(&mut self.cells[row][column], character);
        if old != character {
            self.canvas.replace(column, row, old, character);
        }
    }

    /// Removes everything and starts at the top again.
    pub fn clear(&mut self) {
        self.canvas.clear();
        self.cells = [[b' '; MAX_COLUMNS]; MAX_ROWS];
        (self.column, self.row, self.cursor) = (0, 0, None);
        crate::cpu::flush_writes();
    }

    /// Shows or hides a line below the place of the next character.
    pub fn show_cursor(&mut self, visible: bool) {
        if visible == self.cursor.is_some() || self.canvas.columns == 0 || self.canvas.rows == 0 {
            return;
        }
        if visible {
            // The cursor cannot wait for the next character like the text does.
            if self.row == self.canvas.rows {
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
    u8::try_from(character).unwrap_or(u8::MAX)
}

impl fmt::Write for Console {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if self.canvas.columns == 0 || self.canvas.rows == 0 {
            return Ok(());
        }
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

/// Shows a crash message when the console cannot, because the crash happened
/// while it was drawing. It keeps no copy of the text, so it needs little stack
/// and depends on nothing the console may have left half done.
pub struct PanicScreen {
    canvas: Canvas,
    column: usize,
    row: usize,
    started: bool,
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

    fn new_line(&mut self) {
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

/// Draws into ordinary memory and checks every pixel.
pub fn self_test(memory: &mut [u32; 1024]) {
    const UNTOUCHED: u32 = 0xdead_beef;
    let base = memory.as_mut_ptr();
    // Room for 3 characters by 2 lines, with 2 unused pixels after each row.
    let (width, height, stride) = (32, 28, 34);

    for (format, background, foreground) in [
        (PixelFormat::Rgb, 0x001c_1410, 0x00e6_ded8),
        (PixelFormat::Bgr, 0x0010_141c, 0x00d8_dee6),
    ] {
        let framebuffer = Framebuffer {
            base,
            width,
            height,
            stride,
            format,
        };
        let check = |lines: [&[u8; 3]; 2]| {
            for i in 0..memory.len() {
                let (x, y) = (i % stride, i / stride);
                let expected = if x >= width || y >= height {
                    UNTOUCHED
                } else if is_lit(lines, x, y) {
                    foreground
                } else {
                    background
                };
                // SAFETY: `i` is inside `memory`.
                let pixel = unsafe { base.add(i).read_volatile() };
                assert_eq!(pixel, expected, "{format:?} pixel at {x}, {y}");
            }
        };
        // SAFETY: `memory` is ours, and big enough for the framebuffer. The
        // console is out of use before the panic screen draws.
        unsafe {
            (0..memory.len()).for_each(|i| base.add(i).write_volatile(UNTOUCHED));
            // Wraps after "abc" and scrolls twice.
            let _ = fmt::Write::write_str(&mut Console::new(framebuffer), "abcd\nAI\n\u{e9}g");
            check([b"AI ", b"\xe9g "]);
            // Erases into the line before, and leaves no trace of the cursor.
            let mut console = Console::new(framebuffer);
            let _ = fmt::Write::write_str(&mut console, "abcde\u{8}\u{8}\u{8}");
            check([b"ab ", b"   "]);
            console.show_cursor(true);
            let cursor = base.add((MARGIN + font::SIZE) * stride + MARGIN + 2 * font::SIZE);
            assert_eq!(cursor.read_volatile(), foreground, "{format:?} cursor");
            let _ = fmt::Write::write_str(&mut console, "x");
            check([b"abx", b"   "]);
            console.show_cursor(true);
            console.clear();
            check([b"   ", b"   "]);
            let _ = fmt::Write::write_str(&mut console, "a");
            check([b"a  ", b"   "]);
            let _ = fmt::Write::write_str(&mut PanicScreen::new(framebuffer), "R2D2\nlost");
            check([b"R2D", b"2  "]);
        }
    }
}

/// Should this pixel of the test screen be part of a letter?
fn is_lit(lines: [&[u8; 3]; 2], x: usize, y: usize) -> bool {
    let (Some(x), Some(y)) = (x.checked_sub(MARGIN), y.checked_sub(MARGIN)) else {
        return false;
    };
    let (column, row) = (x / font::SIZE, y / LINE_HEIGHT);
    if column >= 3 || row >= 2 || y % LINE_HEIGHT >= font::SIZE {
        return false;
    }
    let glyph = font::glyph(lines[row][column]);
    glyph[y % LINE_HEIGHT] & (0x80 >> (x % font::SIZE)) != 0
}

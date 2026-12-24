//! Text on the screen.

mod font;
mod logo;
mod splash;

use crate::drivers::pci::SharedMemory;
use logo::Logo;
use splash::Splash;

use core::{fmt, mem, mem::size_of};

const BACKGROUND: [u8; 3] = [0x10, 0x14, 0x1c];
const FOREGROUND: [u8; 3] = [0xd8, 0xde, 0xe6];

/// What shows where the mouse is. `X` is dark and `o` is light.
const POINTER: [&[u8; 8]; 12] = [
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

    /// Paints one pixel, unless it is off the screen.
    fn paint(&self, x: usize, y: usize, color: u32) {
        self.fill(x, y, 1, 1, color);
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

    fn hide_pointer(&mut self) {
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
    fn paint_pointer(&self, color: impl Fn(usize, usize, bool) -> u32) {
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
    fn is_lit(&self, x: usize, y: usize) -> bool {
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
    logo::self_test();
    splash::self_test();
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
            // The pointer leaves everything as it was, also at the edges.
            let mut places = (0..width).flat_map(|x| (0..height).map(move |y| (x, y)));
            assert!(places.all(|(x, y)| {
                console.show_pointer(x, y);
                base.add(y * stride + x).read_volatile() == 0
            }));
            let _ = fmt::Write::write_str(&mut console, "b");
            check([b"ab ", b"   "]);
            console.show_cursor(true);
            console.show_pointer(MARGIN + 2 * font::SIZE, MARGIN);
            console.show_pointer(0, 0);
            assert_eq!(cursor.read_volatile(), foreground, "{format:?} cursor");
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

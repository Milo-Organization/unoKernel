//! The pixels of the screen, and drawing on them.

use super::{BACKGROUND, FOREGROUND, LINE_HEIGHT, MARGIN, MAX_COLUMNS, MAX_ROWS};
use core::mem::size_of;
use uno_shared::font;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    /// Red in the lowest byte.
    Rgb,
    /// Blue in the lowest byte.
    Bgr,
}

impl PixelFormat {
    pub(super) fn pack(self, [red, green, blue]: [u8; 3]) -> u32 {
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
pub(super) struct Canvas {
    pub(super) framebuffer: Framebuffer,
    pub(super) foreground: u32,
    pub(super) background: u32,
    /// Screen pixels per font pixel, in both directions.
    pub(super) scale: usize,
    /// How much text fits. Never more than the maximum above, and zero if the
    /// screen is too small for a single character.
    pub(super) columns: usize,
    pub(super) rows: usize,
}

impl Canvas {
    /// # Safety
    /// `framebuffer` must describe mapped screen memory, and nothing else may
    /// draw on it at the same time as this canvas.
    pub(super) unsafe fn new(framebuffer: Framebuffer) -> Self {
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

    pub(super) fn clear(&self) {
        let Framebuffer { width, height, .. } = self.framebuffer;
        self.fill(0, 0, width, height, self.background);
    }

    /// Paints one pixel, unless it is off the screen.
    pub(super) fn paint(&self, x: usize, y: usize, color: u32) {
        self.fill(x, y, 1, 1, color);
    }

    /// Paints a rectangle, leaving out any part that is off the screen.
    pub(super) fn fill(&self, left: usize, top: usize, width: usize, height: usize, color: u32) {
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
    pub(super) fn underline(&self, column: usize, row: usize, color: u32) {
        let scale = self.scale;
        let left = (MARGIN + column * font::SIZE) * scale;
        let top = (MARGIN + row * LINE_HEIGHT + font::SIZE) * scale;
        self.fill(left, top, font::SIZE * scale, scale, color);
    }

    /// Turns one character into another, painting only the pixels that differ.
    pub(super) fn replace(&self, column: usize, row: usize, old: u8, new: u8) {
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

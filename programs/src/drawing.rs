//! Draws rectangles, text and pictures into memory.

use super::font;
use core::ops::Range;

// The paths also work when a test includes this file from another place.
#[path = "drawing/round.rs"]
mod round;
#[path = "drawing/shadow.rs"]
mod shadow;

pub use round::{Corners, coverage};

/// How wide every character is.
pub const CHARACTER_WIDTH: i32 = font::SIZE as i32;
/// How high they are, without space between lines. The font has half as many rows.
pub const CHARACTER_HEIGHT: i32 = font::SIZE as i32 * 2;

/// A part of a picture. It can also reach over the edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }

    /// What is in both. This can be empty.
    pub fn overlap(&self, other: &Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        Self {
            x,
            y,
            width: self.right().min(other.right()).saturating_sub(x).max(0),
            height: self.bottom().min(other.bottom()).saturating_sub(y).max(0),
        }
    }

    /// The smallest one that has both in it.
    pub fn around(&self, other: &Self) -> Self {
        if self.is_empty() {
            return *other;
        }
        if other.is_empty() {
            return *self;
        }
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self {
            x,
            y,
            width: self.right().max(other.right()).saturating_sub(x),
            height: self.bottom().max(other.bottom()).saturating_sub(y),
        }
    }

    /// Without a border on all sides.
    pub fn inside(&self, border: i32) -> Self {
        Self {
            x: self.x + border,
            y: self.y + border,
            width: self.width - 2 * border,
            height: self.height - 2 * border,
        }
    }

    pub fn moved(&self, x: i32, y: i32) -> Self {
        Self {
            x: self.x.saturating_add(x),
            y: self.y.saturating_add(y),
            ..*self
        }
    }
}

/// Mixes two colors. With 256, only the second one is left.
pub fn mix(one: u32, two: u32, amount: u32) -> u32 {
    let part = |shift: u32| {
        let (one, two) = (one >> shift & 0xFF, two >> shift & 0xFF);
        (one * (256 - amount) + two * amount) >> 8 << shift
    };
    part(0) | part(8) | part(16)
}

/// Pixels to draw on. Everything outside of `clip` stays as it is.
pub struct Canvas<'a> {
    pixels: &'a mut [u32],
    width: i32,
    height: i32,
    pub clip: Area,
}

impl<'a> Canvas<'a> {
    /// There have to be enough pixels for all rows, which are next to each other.
    pub fn new(pixels: &'a mut [u32], width: u32, height: u32) -> Self {
        let needed = width as usize * height as usize;
        assert!(needed <= pixels.len() && needed <= i32::MAX as usize);
        let (width, height) = (width as i32, height as i32);
        Self {
            pixels,
            width,
            height,
            clip: Area::new(0, 0, width, height),
        }
    }

    pub fn area(&self) -> Area {
        Area::new(0, 0, self.width, self.height)
    }

    /// The part of a row that may change.
    pub(super) fn row(&mut self, y: i32, columns: Range<i32>) -> &mut [u32] {
        let start = y as usize * self.width as usize;
        &mut self.pixels[start + columns.start as usize..start + columns.end as usize]
    }

    pub(super) fn visible(&self, area: &Area) -> Area {
        let visible = area.overlap(&self.clip).overlap(&self.area());
        // An empty one can be anywhere, even where there are no pixels.
        if visible.is_empty() {
            return Area::default();
        }
        visible
    }

    pub fn fill(&mut self, area: Area, color: u32) {
        let area = self.visible(&area);
        for y in area.y..area.bottom() {
            self.row(y, area.x..area.right()).fill(color);
        }
    }

    /// Mixes a color with what is there. With 256, nothing of that is left.
    pub fn shade(&mut self, area: Area, color: u32, amount: u32) {
        let area = self.visible(&area);
        for y in area.y..area.bottom() {
            for pixel in self.row(y, area.x..area.right()) {
                *pixel = mix(*pixel, color, amount);
            }
        }
    }

    /// Goes from one color at the top to another one at the bottom.
    pub fn fade(&mut self, area: Area, top: u32, bottom: u32) {
        let height = area.height.max(1) as u32;
        let visible = self.visible(&area);
        for y in visible.y..visible.bottom() {
            let color = mix(top, bottom, (y - area.y) as u32 * 256 / height);
            self.row(y, visible.x..visible.right()).fill(color);
        }
    }

    /// Only the edge, which is one pixel wide.
    pub fn frame(&mut self, area: Area, color: u32) {
        let Area {
            x,
            y,
            width,
            height,
        } = area;
        self.fill(Area::new(x, y, width, 1), color);
        self.fill(Area::new(x, area.bottom() - 1, width, 1), color);
        self.fill(Area::new(x, y, 1, height), color);
        self.fill(Area::new(area.right() - 1, y, 1, height), color);
    }

    /// Fills an area with round corners.
    pub fn fill_round(&mut self, area: Area, radius: i32, color: u32) {
        self.round(area, radius, color, 256);
    }

    /// Copies a part of another picture, which has `stride` pixels in every row.
    /// `area` says where all of it would go.
    pub fn copy(&mut self, area: Area, from: &[u32], stride: usize) {
        let visible = self.visible(&area);
        let width = visible.width as usize;
        for y in visible.y..visible.bottom() {
            let start = (y - area.y) as usize * stride + (visible.x - area.x) as usize;
            if let Some(from) = from.get(start..start + width) {
                self.row(y, visible.x..visible.right())
                    .copy_from_slice(from);
            }
        }
    }

    /// Like `copy`, for a picture that is not everywhere. The top byte of its pixels
    /// says how much of each one there is: 0 for nothing, and 255 for all.
    pub fn blend(&mut self, area: Area, from: &[u32], stride: usize) {
        let visible = self.visible(&area);
        for y in visible.y..visible.bottom() {
            let start = (y - area.y) as usize * stride + (visible.x - area.x) as usize;
            let row = self.row(y, visible.x..visible.right());
            for (pixel, &color) in row.iter_mut().zip(from.get(start..).unwrap_or(&[])) {
                let share = color >> 24;
                // From 0..=255 to 0..=256.
                *pixel = mix(*pixel, color, share + (share >> 7));
            }
        }
    }

    pub fn character(&mut self, x: i32, y: i32, character: char, color: u32) {
        let area = Area::new(x, y, CHARACTER_WIDTH, CHARACTER_HEIGHT);
        let visible = self.visible(&area);
        let code = u8::try_from(character).unwrap_or(u8::MAX);
        let glyph = font::glyph(code);
        for row in visible.y..visible.bottom() {
            let bits = glyph[((row - y) / 2) as usize];
            if bits == 0 {
                continue;
            }
            for column in visible.x..visible.right() {
                if bits & (0x80 >> (column - x)) != 0 {
                    self.pixels[(row * self.width + column) as usize] = color;
                }
            }
        }
    }

    /// Writes one line, and returns where it ends.
    pub fn text(&mut self, x: i32, y: i32, text: &str, color: u32) -> i32 {
        let mut x = x;
        for character in text.chars() {
            if x < self.clip.right() {
                self.character(x, y, character, color);
            }
            x = x.saturating_add(CHARACTER_WIDTH);
        }
        x
    }

    /// Writes one line in the middle of an area. If it is too long, the end is
    /// missing.
    pub fn text_in(&mut self, area: Area, text: &str, color: u32) {
        if self.visible(&area).is_empty() {
            return;
        }
        let width = width_of(text).min(area.width);
        let clip = self.clip;
        self.clip = clip.overlap(&area);
        let x = area.x + (area.width - width) / 2;
        let y = area.y + (area.height - CHARACTER_HEIGHT) / 2;
        self.text(x, y, text, color);
        self.clip = clip;
    }
}

pub fn width_of(text: &str) -> i32 {
    text.chars().count() as i32 * CHARACTER_WIDTH
}

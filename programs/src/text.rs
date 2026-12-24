//! Writes text with the fonts that are built in: Google Sans Flex for
//! everything, and JetBrains Mono where all characters need the same width.
//!
//! Characters start at exact places between pixels, so that the space between
//! them is even. Lines sit on whole pixels, which keeps them sharp. Mono text
//! goes on a grid of whole pixels, so that terminals line up.

#[path = "text/face.rs"]
mod face;
#[path = "text/lines.rs"]
mod lines;

use super::drawing::{Area, Canvas};
use super::outline::{self, Contrast, Packed};
use face::Face;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font {
    Regular,
    Medium,
    Bold,
    Mono,
    MonoBold,
}

impl Font {
    const fn is_mono(self) -> bool {
        matches!(self, Font::Mono | Font::MonoBold)
    }

    fn face(self) -> Face<'static> {
        Face::new(match self {
            Font::Regular => include_bytes!("../../assets/fonts/sans-regular.bin"),
            Font::Medium => include_bytes!("../../assets/fonts/sans-medium.bin"),
            Font::Bold => include_bytes!("../../assets/fonts/sans-bold.bin"),
            Font::Mono => include_bytes!("../../assets/fonts/mono-regular.bin"),
            Font::MonoBold => include_bytes!("../../assets/fonts/mono-bold.bin"),
        })
    }
}

/// The units that the font files use for one size of the text.
const UNITS: i32 = 1000;
/// The height of capital letters, in those units.
const SANS_CAPITALS: i32 = 716;
const MONO_CAPITALS: i32 = 730;
/// How wide every character of the mono fonts is.
const MONO_ADVANCE: i32 = 600;
/// Bigger sizes than this make no sense on any screen.
const BIGGEST: i32 = 1000;

/// A font at a size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    pub font: Font,
    /// In pixels per em.
    pub size: i32,
}

impl Style {
    /// For a clock that fills a panel.
    pub const HERO: Style = Style::new(Font::Bold, 64);
    pub const TITLE_LARGE: Style = Style::new(Font::Bold, 28);
    pub const TITLE: Style = Style::new(Font::Bold, 20);
    pub const HEADING: Style = Style::new(Font::Medium, 16);
    pub const BODY: Style = Style::new(Font::Regular, 14);
    pub const LABEL: Style = Style::new(Font::Medium, 13);
    pub const SMALL: Style = Style::new(Font::Medium, 12);
    /// For the terminal and for code.
    pub const CODE: Style = Style::new(Font::Mono, 14);

    pub const fn new(font: Font, size: i32) -> Self {
        Self { font, size }
    }

    fn pixels(&self) -> i32 {
        self.size.clamp(0, BIGGEST)
    }

    /// From the top of one line to the top of the next one.
    pub const fn line_height(&self) -> i32 {
        let size = if self.size < 0 {
            0
        } else if self.size > BIGGEST {
            BIGGEST
        } else {
            self.size
        };
        if self.font.is_mono() {
            (size * 132 + 50) / 100
        } else {
            (size * 5 + 3) / 4
        }
    }

    /// From the top of a line down to where the letters stand. It puts capital
    /// letters in the middle of the line.
    pub const fn ascent(&self) -> i32 {
        let capitals = if self.font.is_mono() {
            MONO_CAPITALS
        } else {
            SANS_CAPITALS
        };
        let size = if self.size < 0 {
            0
        } else if self.size > BIGGEST {
            BIGGEST
        } else {
            self.size
        };
        (self.line_height() * UNITS + size * capitals + UNITS) / (2 * UNITS)
    }
}

/// The width and height of one character of mono text, for terminals.
pub fn cell(style: Style) -> (i32, i32) {
    let width = (style.pixels() * MONO_ADVANCE + UNITS / 2) / UNITS;
    (width, style.line_height())
}

/// Goes along a line of text. Everything that measures or draws uses this, so
/// that they always agree.
#[derive(Clone, Copy)]
struct Pen {
    face: Face<'static>,
    size: i32,
    /// The width of a character for mono text, in pixels.
    cell: Option<i32>,
    /// How far this is, in units of the font times pixels per em. That is exact.
    far: i64,
    last: Option<char>,
}

impl Pen {
    fn new(style: Style) -> Self {
        Self {
            face: style.font.face(),
            size: style.pixels(),
            cell: style.font.is_mono().then(|| cell(style).0),
            far: 0,
            last: None,
        }
    }

    /// The font and place of a character. The sans fonts have no arrows, check
    /// marks and the like, which then come from the mono font.
    fn find(&self, character: char) -> (Face<'static>, usize) {
        let index = self.face.index(character);
        if index == self.face.glyphs && self.cell.is_none() {
            let mono = Font::Mono.face();
            let other = mono.index(character);
            if other < mono.glyphs {
                return (mono, other);
            }
        }
        (self.face, index)
    }

    /// Moves over a character, and returns where it starts, in 1/64 pixels.
    fn place(&mut self, character: char, face: Face, index: usize) -> i64 {
        if let Some(width) = self.cell {
            let start = self.far;
            self.far += i64::from(width) * i64::from(UNITS);
            return start * 64 / i64::from(UNITS);
        }
        if let Some(last) = self.last {
            self.far += i64::from(self.face.kerning(last, character) * self.size);
        }
        self.last = Some(character);
        let start = self.far;
        self.far += i64::from(face.advance(index) * self.size);
        start * 64 / i64::from(UNITS)
    }

    /// The width of everything so far, in whole pixels.
    fn width(&self) -> i32 {
        let units = i64::from(UNITS);
        ((self.far.max(0) + units - 1) / units).min(i64::from(i32::MAX)) as i32
    }
}

/// How wide a line of text gets.
pub fn width(style: Style, text: &str) -> i32 {
    let mut pen = Pen::new(style);
    for character in text.chars() {
        let (face, index) = pen.find(character);
        pen.place(character, face, index);
    }
    pen.width()
}

/// Makes the soft pixels at the edges of small letters stronger, more so the
/// bigger `boost` is, out of 256.
const fn contrast(boost: u32) -> Contrast {
    let mut table = [0; 257];
    let mut cover = 0;
    while cover <= 256 {
        let more = cover * (256 - cover) / 256 * boost / 256;
        table[cover as usize] = (cover + more) as u16;
        cover += 1;
    }
    table
}

/// Light letters on dark look thinner than they are, so they get more.
static LIGHT_TEXT: Contrast = contrast(90);
static DARK_TEXT: Contrast = contrast(40);
/// Letters from this size on need no help.
const BIG_TEXT: i32 = 24;

fn contrast_for(size: i32, color: u32) -> Option<&'static Contrast> {
    if size >= BIG_TEXT {
        return None;
    }
    let [_, red, green, blue] = color.to_be_bytes().map(u32::from);
    let is_light = red * 2 + green * 5 + blue > 128 * 8;
    Some(if is_light { &LIGHT_TEXT } else { &DARK_TEXT })
}

impl Canvas<'_> {
    /// Writes one line. `y` is the top of the line box, which is `line_height`
    /// high. Returns the x where it ends.
    pub fn write(&mut self, x: i32, y: i32, style: Style, text: &str, color: u32) -> i32 {
        self.write_faded(x, y, style, text, color, 256)
    }

    /// Like `write`, but what is there shines through; alpha 0..=256.
    pub fn write_faded(
        &mut self,
        x: i32,
        y: i32,
        style: Style,
        text: &str,
        color: u32,
        alpha: u32,
    ) -> i32 {
        let mut pen = Pen::new(style);
        self.write_from(&mut pen, x, y, style, text, color, alpha);
        x.saturating_add(pen.width())
    }

    /// In the middle of an area, both ways. A text that is too long gets "…" at
    /// the end.
    pub fn write_in(&mut self, area: Area, style: Style, text: &str, color: u32) {
        self.write_fitted(area, style, text, color, true);
    }

    /// In the middle up and down, from the left. A text that is too long gets
    /// "…" at the end.
    pub fn write_left(&mut self, area: Area, style: Style, text: &str, color: u32) {
        self.write_fitted(area, style, text, color, false);
    }

    fn write_fitted(
        &mut self,
        area: Area,
        style: Style,
        text: &str,
        color: u32,
        is_centered: bool,
    ) {
        // Letters can reach a bit above and below their line.
        let reach = Area {
            y: area.y.saturating_sub(area.height),
            height: area.height.saturating_mul(3),
            ..area
        };
        if area.is_empty() || self.visible(&reach).is_empty() {
            return;
        }
        let mut shown = text;
        let mut full = width(style, text);
        let mut mark = "";
        if full > area.width {
            mark = "…";
            let room = area.width.saturating_sub(width(style, mark));
            if room < 0 {
                return;
            }
            let mut pen = Pen::new(style);
            let mut length = 0;
            for (at, character) in text.char_indices() {
                let (face, index) = pen.find(character);
                pen.place(character, face, index);
                if pen.width() > room {
                    break;
                }
                length = at + character.len_utf8();
            }
            shown = text[..length].trim_end();
            full = width(style, shown).saturating_add(width(style, mark));
        }
        let space = if is_centered {
            (area.width.saturating_sub(full) / 2).max(0)
        } else {
            0
        };
        let x = area.x.saturating_add(space);
        let y = area
            .y
            .saturating_add((area.height.saturating_sub(style.line_height())) / 2);
        let end = self.write(x, y, style, shown, color);
        if !mark.is_empty() {
            self.write(end, y, style, mark, color);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn write_from(
        &mut self,
        pen: &mut Pen,
        x: i32,
        y: i32,
        style: Style,
        text: &str,
        color: u32,
        alpha: u32,
    ) {
        let size = pen.size;
        let line = Area::new(x, y, i32::MAX, style.line_height());
        let baseline = y.saturating_add(style.ascent());
        let contrast = contrast_for(size, color);
        let clip = self.visible(&self.area());
        // Whole lines above or below of what can change need no drawing.
        let is_hidden =
            baseline.saturating_add(size) <= clip.y || line.y.saturating_sub(size) >= clip.bottom();
        for character in text.chars() {
            let (face, index) = pen.find(character);
            let start = pen.place(character, face, index);
            let start = start.saturating_add(i64::from(x) * 64);
            let left = start >> 6;
            if is_hidden || left - i64::from(size) >= i64::from(clip.right()) {
                continue;
            }
            if left + 2 * i64::from(size) <= i64::from(clip.x) {
                continue;
            }
            // Both fit, as the pixels of the screen are not far from them.
            let (start, left) = (start as i32, left as i32);
            if let Some(width) = pen.cell
                && lines::has(character)
            {
                let cell = Area::new(left, y, width, line.height);
                self.line_character(cell, size, character, color, alpha);
                continue;
            }
            let glyph = face.glyph(index);
            if glyph.outline.is_empty() {
                continue;
            }
            let up = |units: i32| (units * size + UNITS - 1).div_euclid(UNITS);
            let bounds = Area::new(
                left + (glyph.x_min * size).div_euclid(UNITS) - 1,
                baseline - up(glyph.y_max),
                up(glyph.x_max - glyph.x_min) + 3,
                up(glyph.y_max) + up(-glyph.y_min),
            );
            if self.visible(&bounds).is_empty() {
                continue;
            }
            let origin = (start, baseline.saturating_mul(64));
            let steps = Packed::new(glyph.outline, size, UNITS, origin, true);
            outline::fill_within(self, bounds, steps, color, alpha, contrast);
        }
    }
}

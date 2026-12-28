//! Writes text with the fonts that are built in: Google Sans Flex for
//! everything, and JetBrains Mono where all characters need the same width. Letters
//! that they do not have come from a file with those of many languages.
//!
//! Characters start at exact places between pixels, so that the space between
//! them is even. Lines sit on whole pixels, which keeps them sharp. Mono text
//! goes on a grid of whole pixels, so that terminals line up.

mod cache;
mod face;
mod letters;
mod lines;
mod order;

use super::drawing::{Area, Canvas};
use super::outline::{self, Contrast, Packed};
use face::{Face, Glyph};
use order::Line;
pub use order::{has_right_to_left, is_mark, levels, reorder, starts_right_to_left};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font {
    Regular,
    Medium,
    Bold,
    Mono,
    MonoBold,
    /// Regular text that leans to the right.
    Slanted,
    BoldSlanted,
}

/// The distance between the places where letters can start, in 1/64 pixels.
const STEP: i32 = 16;
/// How far slanted letters lean, in 1/64 of their height.
const LEAN: i32 = 13;

impl Font {
    const fn is_mono(self) -> bool {
        matches!(self, Font::Mono | Font::MonoBold)
    }

    const fn lean(self) -> i32 {
        match self {
            Font::Slanted | Font::BoldSlanted => LEAN,
            _ => 0,
        }
    }

    fn face(self) -> Face<'static> {
        Face::new(match self {
            Font::Regular | Font::Slanted => {
                include_bytes!("../../../../assets/fonts/sans-regular.bin")
            }
            Font::Medium => include_bytes!("../../../../assets/fonts/sans-medium.bin"),
            Font::Bold | Font::BoldSlanted => {
                include_bytes!("../../../../assets/fonts/sans-bold.bin")
            }
            Font::Mono => include_bytes!("../../../../assets/fonts/mono-regular.bin"),
            Font::MonoBold => include_bytes!("../../../../assets/fonts/mono-bold.bin"),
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

/// Characters that only say something about others, and that nobody sees.
fn is_hidden(character: char) -> bool {
    matches!(character, '\u{AD}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{2069}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}'
        | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0000}'..='\u{E0FFF}')
}

/// How many places a character takes in a terminal. Those of East Asia are as wide as
/// two others, and signs on top of others take none.
pub fn columns(character: char) -> usize {
    if is_hidden(character) || is_mark(character) {
        return 0;
    }
    let is_wide = matches!(character, '\u{1100}'..='\u{115F}' | '\u{2E80}'..='\u{303E}'
        | '\u{3041}'..='\u{33FF}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{A4CF}'
        | '\u{AC00}'..='\u{D7A3}' | '\u{F900}'..='\u{FAFF}' | '\u{FE30}'..='\u{FE6F}'
        | '\u{FF00}'..='\u{FF60}' | '\u{FFE0}'..='\u{FFE6}' | '\u{1F300}'..='\u{1F64F}'
        | '\u{1F900}'..='\u{1F9FF}' | '\u{20000}'..='\u{3FFFD}');
    if is_wide { 2 } else { 1 }
}

/// Goes along a line of text. Everything that measures or draws uses this, so
/// that they always agree.
#[derive(Clone, Copy)]
struct Pen {
    font: Font,
    face: Face<'static>,
    size: i32,
    /// The width of a character for mono text, in pixels.
    cell: Option<i32>,
    /// How far this is, in units of the font times pixels per em. That is exact.
    far: i64,
    last: Option<char>,
    /// Where the last character that is no mark starts, and how wide it is.
    under: (i64, i64),
}

impl Pen {
    fn new(style: Style) -> Self {
        Self {
            font: style.font,
            face: style.font.face(),
            size: style.pixels(),
            cell: style.font.is_mono().then(|| cell(style).0),
            far: 0,
            last: None,
            under: (0, 0),
        }
    }

    /// What a character looks like. If no font has it, that is a box.
    fn find(&self, character: char) -> Glyph<'static> {
        let index = self.face.index(character);
        let glyph = self.face.glyph(index);
        if is_hidden(character) {
            return Glyph {
                outline: &[],
                advance: 0,
                ..glyph
            };
        }
        if index < self.face.glyphs {
            return glyph;
        }
        if self.cell.is_none() {
            // The sans fonts have no arrows, check marks and the like.
            let mono = Font::Mono.face();
            let other = mono.index(character);
            if other < mono.glyphs {
                return mono.glyph(other);
            }
        }
        let found = letters::find(self.font, character).unwrap_or(glyph);
        let room = MONO_ADVANCE * columns(character) as i32;
        if self.cell.is_some() && found.advance > room && room > 0 {
            // It gets smaller, so that it does not reach into the next one.
            return Glyph {
                units: found.units * found.advance / room,
                advance: room,
                ..found
            };
        }
        found
    }

    /// Moves over a character, and returns where it starts, in 1/64 pixels.
    fn place(&mut self, character: char, glyph: &Glyph) -> i64 {
        let units = i64::from(UNITS);
        let advance = i64::from(glyph.advance * self.size);
        if advance == 0 && is_mark(character) {
            let (start, width) = self.under;
            let start = if glyph.x_min < 0 {
                start + width
            } else {
                // Some fonts leave it to others to find the middle of the letter.
                let both = i64::from((glyph.x_min + glyph.x_max) * self.size);
                start + (width - both * units / i64::from(glyph.units.max(1))) / 2
            };
            return start * 64 / units;
        }
        if let Some(width) = self.cell {
            let room = i64::from(width) * columns(character) as i64 * units;
            let is_own = glyph.advance == MONO_ADVANCE;
            // Those of other fonts go into the middle of their place.
            let before = if is_own { 0 } else { (room - advance) / 2 };
            let start = self.far + before.max(0);
            self.far += room;
            self.under = (start, advance);
            return start * 64 / units;
        }
        if let Some(last) = self.last {
            self.far += i64::from(self.face.kerning(last, character) * self.size);
        }
        self.last = Some(character);
        let start = self.far;
        self.far += advance;
        self.under = (start, advance);
        start * 64 / units
    }

    fn add(&mut self, text: &str) {
        let mut add = |character| {
            let glyph = self.find(character);
            self.place(character, &glyph);
        };
        if has_right_to_left(text)
            && let Some(line) = Line::new(text, None)
        {
            line.pieces().iter().for_each(|piece| add(piece.character));
        } else {
            text.chars().for_each(add);
        }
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
    pen.add(text);
    pen.width()
}

/// Tells where each character of a line is: its place in the text, its left and right
/// side, and whether it goes from right to left.
pub fn places(style: Style, text: &str, tell: &mut dyn FnMut(usize, i32, i32, bool)) {
    let mut pen = Pen::new(style);
    let mut add = |place, character, turns| {
        let left = pen.width();
        let glyph = pen.find(character);
        pen.place(character, &glyph);
        tell(place, left, pen.width(), turns);
    };
    if has_right_to_left(text)
        && let Some(line) = Line::new(text, None)
    {
        for piece in line.pieces() {
            add(
                piece.place.into(),
                piece.character,
                piece.is_right_to_left(),
            );
        }
    } else {
        let characters = text.chars().enumerate();
        characters.for_each(|(place, character)| add(place, character, false));
    }
}

/// Where the cursor is in a line, if so many characters are before it.
pub fn cursor(style: Style, text: &str, place: usize) -> i32 {
    if !has_right_to_left(text) {
        let end = text
            .char_indices()
            .nth(place)
            .map_or(text.len(), |(at, _)| at);
        return width(style, &text[..end]);
    }
    // It is behind the character before, on the side where the next one goes.
    let wanted = place.saturating_sub(1);
    let mut found = 0;
    places(style, text, &mut |at, left, right, turns| {
        if at == wanted {
            found = if turns == (place > 0) { left } else { right };
        }
    });
    found
}

/// The place in a line that is closest to a point.
pub fn place_at(style: Style, text: &str, x: i32) -> usize {
    let count = text.chars().count();
    let (mut best, mut distance) = (0, u32::MAX);
    let mut check = |place, side: i32| {
        if side.abs_diff(x) < distance {
            (best, distance) = (place, side.abs_diff(x));
        }
    };
    places(style, text, &mut |place, left, right, turns| {
        let (start, end) = if turns { (right, left) } else { (left, right) };
        check(place, start);
        check((place + 1).min(count), end);
    });
    best
}

/// Measures a line that grows bit by bit, without starting over each time.
#[derive(Clone, Copy)]
pub struct Ruler(Pen);

impl Ruler {
    pub fn new(style: Style) -> Self {
        Self(Pen::new(style))
    }

    pub fn add(&mut self, text: &str) {
        self.0.add(text);
    }

    /// The width of everything so far.
    pub fn width(&self) -> i32 {
        self.0.width()
    }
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
        self.write_toward(x, y, style, text, color, alpha, None)
    }

    /// Like `write_faded`, for a part of a line that goes in one direction. If nobody
    /// knows which one, the first letter decides.
    #[allow(clippy::too_many_arguments)]
    pub fn write_toward(
        &mut self,
        x: i32,
        y: i32,
        style: Style,
        text: &str,
        color: u32,
        alpha: u32,
        is_right_to_left: Option<bool>,
    ) -> i32 {
        let mut pen = Pen::new(style);
        if (is_right_to_left == Some(true) || has_right_to_left(text))
            && let Some(line) = Line::new(text, is_right_to_left)
        {
            let mut characters = line.pieces().iter().map(|piece| piece.character);
            self.write_from(&mut pen, x, y, style, &mut characters, color, alpha);
        } else {
            self.write_from(&mut pen, x, y, style, &mut text.chars(), color, alpha);
        }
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
                let glyph = pen.find(character);
                pen.place(character, &glyph);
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
        // The end of a text from right to left is on the left.
        let (first, last) = if !mark.is_empty() && starts_right_to_left(shown.chars()) {
            (mark, shown)
        } else {
            (shown, mark)
        };
        let end = self.write(x, y, style, first, color);
        self.write(end, y, style, last, color);
    }

    #[allow(clippy::too_many_arguments)]
    fn write_from(
        &mut self,
        pen: &mut Pen,
        x: i32,
        y: i32,
        style: Style,
        characters: &mut dyn Iterator<Item = char>,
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
        for character in characters {
            let glyph = pen.find(character);
            let start = pen.place(character, &glyph);
            let start = start.saturating_add(i64::from(x) * 64);
            let left = start >> 6;
            if is_hidden || left - i64::from(size) >= i64::from(clip.right()) {
                continue;
            }
            if left + 2 * i64::from(size) <= i64::from(clip.x) {
                continue;
            }
            // Both fit, as the pixels of the screen are not far from them. A quarter of
            // a pixel is exact enough, and lets the same letter look the same more often.
            let start = (start as i32 + STEP / 2).div_euclid(STEP) * STEP;
            let left = start >> 6;
            if let Some(width) = pen.cell
                && lines::has(character)
            {
                let cell = Area::new(left, y, width, line.height);
                self.line_character(cell, size, character, color, alpha);
                continue;
            }
            if glyph.outline.is_empty() {
                continue;
            }
            let units = glyph.units.max(1);
            let up = |length: i32| (length * size + units - 1).div_euclid(units);
            let lean = style.font.lean();
            let (left_lean, right_lean) = (
                (up(-glyph.y_min).max(0) * lean + 63) / 64,
                (up(glyph.y_max).max(0) * lean + 63) / 64,
            );
            // In 1/64 pixels.
            let extra = glyph.extra * size * 64 / UNITS;
            let bounds = Area::new(
                left + (glyph.x_min * size).div_euclid(units) - 1 - left_lean,
                baseline - up(glyph.y_max),
                up(glyph.x_max - glyph.x_min) + 3 + left_lean + right_lean + (extra + 63) / 64,
                up(glyph.y_max) + up(-glyph.y_min),
            );
            if self.visible(&bounds).is_empty() {
                continue;
            }
            let height = baseline.saturating_mul(64);
            for more in [0, extra] {
                let origin = (start + more, height);
                let looks = cache::Looks {
                    outline: glyph.outline,
                    size,
                    units,
                    place: origin.0 & 63,
                    lean,
                    contrast,
                };
                if self.write_letter(bounds, (origin.0 >> 6, baseline), &looks, color, alpha) {
                    if extra == 0 {
                        break;
                    }
                    continue;
                }
                let steps = Packed::new(glyph.outline, size, units, origin, true);
                let steps = steps.map(move |step| step.leaned(height, lean));
                outline::fill_within(self, bounds, steps, color, alpha, contrast);
                // Twice next to each other looks like a bold one.
                if extra == 0 {
                    break;
                }
            }
        }
    }
}

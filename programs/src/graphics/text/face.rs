//! Reads a font file, which `tools/make-fonts.py` describes.

use super::UNITS;

/// The parts of a font file.
#[derive(Clone, Copy)]
pub(super) struct Face<'a> {
    data: &'a [u8],
    pub(super) glyphs: usize,
    records: usize,
    kerning: usize,
    pairs: usize,
    outlines: usize,
}

const HEADER: usize = 16;
const RECORD: usize = 12;
/// The ASCII characters, and one more to mark the end of the last ones.
const STARTS: usize = 96;

/// One character: its outline, and the box around that in units of the outline.
#[derive(Clone, Copy)]
pub(super) struct Glyph<'a> {
    pub(super) outline: &'a [u8],
    /// How many of them are as long as the size of the text.
    pub(super) units: i32,
    /// How far it is to the next character. This and the next one are in `UNITS`.
    pub(super) advance: i32,
    /// How much wider its lines have to get, because the font has no bold ones.
    pub(super) extra: i32,
    pub(super) x_min: i32,
    pub(super) y_min: i32,
    pub(super) x_max: i32,
    pub(super) y_max: i32,
}

impl<'a> Face<'a> {
    pub(super) fn new(data: &'a [u8]) -> Self {
        let mut face = Self {
            data,
            glyphs: 0,
            records: 0,
            kerning: 0,
            pairs: 0,
            outlines: 0,
        };
        face.glyphs = face.number(12);
        face.pairs = face.number(14);
        face.records = HEADER + 2 * face.glyphs;
        face.kerning = face.records + RECORD * (face.glyphs + 2);
        face.outlines = face.kerning;
        if face.pairs > 0 {
            face.outlines += 2 * STARTS + 2 * face.pairs;
        }
        face
    }

    fn number(&self, at: usize) -> usize {
        match self.data.get(at..at + 2) {
            Some(&[low, high]) => usize::from(u16::from_le_bytes([low, high])),
            _ => 0,
        }
    }

    /// Where a character is in the font. The one behind all others is a box,
    /// for characters that are not there.
    pub(super) fn index(&self, character: char) -> usize {
        // All fonts start with the whole of ASCII, in order.
        if (' '..='~').contains(&character) {
            return character as usize - ' ' as usize;
        }
        if character.is_control() {
            return 0;
        }
        let (mut low, mut high) = (0, self.glyphs);
        while low < high {
            let middle = (low + high) / 2;
            let code = self.number(HEADER + 2 * middle);
            if code == character as usize {
                return middle;
            }
            if code < character as usize {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        self.glyphs
    }

    pub(super) fn glyph(&self, index: usize) -> Glyph<'a> {
        let record = self.records + RECORD * index;
        let signed = |at| i32::from(self.number(record + at) as u16 as i16);
        let start = self.outlines + self.number(record);
        let end = self.outlines + self.number(record + RECORD);
        Glyph {
            outline: self.data.get(start..end).unwrap_or(&[]),
            units: UNITS,
            advance: self.number(record + 2) as i32,
            extra: 0,
            x_min: signed(4),
            y_min: signed(6),
            x_max: signed(8),
            y_max: signed(10),
        }
    }

    /// How much closer or further apart two characters go.
    pub(super) fn kerning(&self, first: char, second: char) -> i32 {
        if self.pairs == 0 || !(' '..='~').contains(&first) || !('!'..='~').contains(&second) {
            return 0;
        }
        let starts = self.kerning + 2 * (first as usize - ' ' as usize);
        let (mut low, mut high) = (self.number(starts), self.number(starts + 2));
        let pairs = self.kerning + 2 * STARTS;
        while low < high {
            let middle = (low + high) / 2;
            let Some(&[character, value]) =
                self.data.get(pairs + 2 * middle..pairs + 2 * middle + 2)
            else {
                return 0;
            };
            if u32::from(character) == second as u32 {
                return 2 * i32::from(value as i8);
            }
            if u32::from(character) < second as u32 {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        0
    }
}

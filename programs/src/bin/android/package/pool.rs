//! The lists of texts that packed XML files and resources have.

use super::Result;
use super::bytes::{byte, part, short, size};
use alloc::string::String;
use alloc::vec::Vec;

/// The number of a kind of chunk, which is what these files are made of.
pub const POOL: usize = 0x0001;

/// One part of a file: what it is, how long its header is, and all of its bytes.
pub struct Chunk<'a> {
    pub kind: usize,
    pub header: usize,
    pub data: &'a [u8],
}

/// Reads the chunk at a place.
pub fn chunk(data: &[u8], place: usize) -> Result<Chunk<'_>> {
    let (header, length) = (short(data, place + 2)?, size(data, place + 4)?);
    if header < 8 || length < header {
        return Err("a resource in the app is damaged");
    }
    Ok(Chunk {
        kind: short(data, place)?,
        header,
        data: part(data, place, length)?,
    })
}

/// All chunks from a place on.
pub fn chunks(data: &[u8], mut place: usize) -> impl Iterator<Item = Result<Chunk<'_>>> {
    core::iter::from_fn(move || {
        if place + 8 > data.len() {
            return None;
        }
        let next = chunk(data, place);
        place = next
            .as_ref()
            .map_or(data.len(), |next| place + next.data.len());
        Some(next)
    })
}

#[derive(Default)]
pub struct Pool<'a> {
    data: &'a [u8],
    count: usize,
    header: usize,
    start: usize,
    has_bytes: bool,
}

impl<'a> Pool<'a> {
    pub fn new(chunk: &Chunk<'a>) -> Result<Self> {
        const BYTES: usize = 1 << 8;
        Ok(Self {
            data: chunk.data,
            count: size(chunk.data, 8)?,
            header: chunk.header,
            start: size(chunk.data, 20)?,
            has_bytes: size(chunk.data, 16)? & BYTES != 0,
        })
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// The text with a number, in 16-bit units as Java has them.
    pub fn units(&self, number: u32) -> Result<Vec<u16>> {
        let number = number as usize;
        if number >= self.count {
            return Err("a resource names a text that is not there");
        }
        let mut place = self.start + size(self.data, self.header + number * 4)?;
        if self.has_bytes {
            // The length in units, then the one in bytes. Long ones take two bytes.
            place += 1 + usize::from(byte(self.data, place)? >> 7);
            let mut length = usize::from(byte(self.data, place)?);
            place += 1;
            if length & 0x80 != 0 {
                length = (length & 0x7F) << 8 | usize::from(byte(self.data, place)?);
                place += 1;
            }
            let text = String::from_utf8_lossy(part(self.data, place, length)?);
            return Ok(text.encode_utf16().collect());
        }
        let mut length = short(self.data, place)?;
        place += 2;
        if length & 0x8000 != 0 {
            length = (length & 0x7FFF) << 16 | short(self.data, place)?;
            place += 2;
        }
        let text = part(self.data, place, length.saturating_mul(2))?;
        let units = text.as_chunks::<2>().0.iter();
        Ok(units.map(|&two| u16::from_le_bytes(two)).collect())
    }

    pub fn text(&self, number: u32) -> Result<String> {
        self.units(number)
            .map(|units| String::from_utf16_lossy(&units))
    }
}

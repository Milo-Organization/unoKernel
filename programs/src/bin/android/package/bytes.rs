//! Numbers and texts in files. Apps come from anywhere, so every place gets checked.

use super::Result;
use alloc::string::String;
use alloc::vec::Vec;

const CUT_OFF: &str = "the file is damaged";

/// `length` bytes from `place` on.
pub fn part(data: &[u8], place: usize, length: usize) -> Result<&[u8]> {
    let end = place.checked_add(length).ok_or(CUT_OFF)?;
    data.get(place..end).ok_or(CUT_OFF)
}

pub fn byte(data: &[u8], place: usize) -> Result<u8> {
    data.get(place).copied().ok_or(CUT_OFF)
}

pub fn short(data: &[u8], place: usize) -> Result<usize> {
    let bytes = part(data, place, 2)?;
    Ok(usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
}

pub fn word(data: &[u8], place: usize) -> Result<u32> {
    let bytes = part(data, place, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// A number that is a place or a count.
pub fn size(data: &[u8], place: usize) -> Result<usize> {
    word(data, place).map(|word| word as usize)
}

/// Goes through a file from one place on.
#[derive(Clone)]
pub struct Reader<'a> {
    pub data: &'a [u8],
    pub place: usize,
}

impl Reader<'_> {
    pub fn byte(&mut self) -> Result<u8> {
        let byte = byte(self.data, self.place)?;
        self.place += 1;
        Ok(byte)
    }

    /// A number that takes fewer bytes if it is small.
    pub fn number(&mut self) -> Result<u32> {
        let mut number = 0;
        for shift in (0..35).step_by(7) {
            let byte = self.byte()?;
            number |= u32::from(byte & 0x7F).checked_shl(shift).unwrap_or(0);
            if byte & 0x80 == 0 {
                return Ok(number);
            }
        }
        Err(CUT_OFF)
    }

    /// The same for one that can be below zero.
    pub fn signed(&mut self) -> Result<i32> {
        let (mut number, mut shift) = (0_i32, 0);
        loop {
            let byte = self.byte()?;
            number |= i32::from(byte & 0x7F).checked_shl(shift).unwrap_or(0);
            shift += 7;
            if byte & 0x80 == 0 {
                // The highest bit that is there says what all higher ones are.
                if shift < 32 && byte & 0x40 != 0 {
                    number |= -1 << shift;
                }
                return Ok(number);
            }
            if shift >= 35 {
                return Err(CUT_OFF);
            }
        }
    }
}

/// The 16-bit units of a text in the form that Java has for files. That is UTF-8, but
/// each half of a large character is on its own, and a zero takes two bytes.
pub fn units(data: &[u8]) -> Vec<u16> {
    let mut units = Vec::with_capacity(data.len());
    let mut bytes = data.iter().map(|&byte| u16::from(byte));
    while let Some(first) = bytes.next() {
        let mut next = || bytes.next().unwrap_or(0) & 0x3F;
        units.push(match first {
            0 => break,
            1..0x80 => first,
            0x80..0xE0 => (first & 0x1F) << 6 | next(),
            _ => (first & 0x0F) << 12 | next() << 6 | next(),
        });
    }
    units
}

pub fn text_of(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

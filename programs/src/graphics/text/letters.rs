//! The letters of many languages, which are too many to be in every program. They are
//! in a file that the kernel loads, and `tools/make-letters.py` describes that.

use super::face::Glyph;
use super::{Font, UNITS};
use crate::{abi, call};
use core::sync::atomic::{AtomicUsize, Ordering};

const RECORD: usize = 16;
/// The section with everything that comes in a single weight.
const OTHERS: usize = 5;

/// Nobody has asked for the file yet, or there is none.
const UNKNOWN: usize = 0;
const NONE: usize = 1;
static ADDRESS: AtomicUsize = AtomicUsize::new(UNKNOWN);
static SIZE: AtomicUsize = AtomicUsize::new(0);

/// The whole file, or nothing if the kernel has none.
fn file() -> &'static [u8] {
    let mut address = ADDRESS.load(Ordering::Acquire);
    if address == UNKNOWN {
        // SAFETY: these take no addresses. Others can ask at the same time, and get the
        // same answers.
        let (size, found) = unsafe {
            let size = call(abi::LETTERS, [0; 4]);
            (size, call(abi::LETTERS, [1, 0, 0, 0]))
        };
        SIZE.store(size.unwrap_or(0) as usize, Ordering::Relaxed);
        address = found.map_or(NONE, |address| address as usize);
        ADDRESS.store(address, Ordering::Release);
    }
    if address == NONE {
        return &[];
    }
    let size = SIZE.load(Ordering::Relaxed);
    // SAFETY: the kernel promises that all of it stays there, and that nobody can
    // change it.
    unsafe { core::slice::from_raw_parts(address as *const u8, size) }
}

fn number(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at + 4)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
}

fn half(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at + 2)?;
    Some(u16::from_le_bytes(bytes.try_into().ok()?))
}

fn find_in(section: &'static [u8], character: char) -> Option<Glyph<'static>> {
    let (units, count) = (number(section, 0)? as i32, number(section, 4)?);
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = (low + high) / 2;
        if number(section, 8 + 4 * middle)? < character as usize {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    if low == count || number(section, 8 + 4 * low)? != character as usize {
        return None;
    }
    let records = 8 + 4 * count;
    let record = records + RECORD * low;
    let start = records + RECORD * count + number(section, record)?;
    let signed = |at| Some(i32::from(half(section, record + at)? as i16));
    Some(Glyph {
        outline: section.get(start..start + usize::from(half(section, record + 4)?))?,
        units,
        advance: i32::from(half(section, record + 6)?) * UNITS / units.max(1),
        x_min: signed(8)?,
        y_min: signed(10)?,
        x_max: signed(12)?,
        y_max: signed(14)?,
        extra: 0,
    })
}

pub(super) fn find(font: Font, character: char) -> Option<Glyph<'static>> {
    let file = file();
    let section = |place: usize| file.get(number(file, 8 + 4 * place)?..);
    let (place, extra) = match font {
        Font::Regular | Font::Slanted => (0, 0),
        Font::Medium => (1, 10),
        Font::Bold | Font::BoldSlanted => (2, 28),
        Font::Mono => (3, 0),
        Font::MonoBold => (4, 28),
    };
    let found = find_in(section(place)?, character);
    found.or_else(|| {
        let glyph = find_in(section(OTHERS)?, character)?;
        Some(Glyph { extra, ..glyph })
    })
}

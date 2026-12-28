//! Finds the files in an APK, which is a ZIP archive.

use super::Result;
use super::bytes::{part, short, size, word};
use super::inflate;
use alloc::borrow::Cow;
use alloc::collections::BTreeMap;
use alloc::string::String;

/// No single file gets larger than this.
const LARGEST: usize = 512 << 20;
/// What stands in front of the list, and in front of each entry of it.
const END: u32 = 0x0605_4B50;
const ENTRY: u32 = 0x0201_4B50;
const FILE: u32 = 0x0403_4B50;

struct Entry {
    /// Where the file starts, with a header of its own.
    place: usize,
    packed: usize,
    size: usize,
    is_packed: bool,
}

pub struct Archive<'a> {
    data: &'a [u8],
    entries: BTreeMap<String, Entry>,
}

impl<'a> Archive<'a> {
    pub fn new(data: &'a [u8]) -> Result<Self> {
        const NONE: &str = "this is no Android app";
        // The end can have a comment with up to 64 KiB behind it.
        let last = data.len().checked_sub(22).ok_or(NONE)?;
        let first = last.saturating_sub(0xFFFF);
        let mut places = (first..=last).rev();
        let is_end = |place: &usize| word(data, *place) == Ok(END);
        let end = places.find(is_end).ok_or(NONE)?;
        let (count, mut place) = (short(data, end + 10)?, size(data, end + 16)?);
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            if word(data, place)? != ENTRY {
                return Err(NONE);
            }
            let name = part(data, place + 46, short(data, place + 28)?)?;
            let name = String::from_utf8_lossy(name).into_owned();
            let entry = Entry {
                place: size(data, place + 42)?,
                packed: size(data, place + 20)?,
                size: size(data, place + 24)?,
                is_packed: match short(data, place + 10)? {
                    0 => false,
                    8 => true,
                    _ => return Err("the app is packed in an unknown way"),
                },
            };
            let more = [28, 30, 32].map(|field| short(data, place + field));
            place += 46;
            for length in more {
                place += length?;
            }
            // The first one counts, so that nothing can hide behind it.
            entries.entry(name).or_insert(entry);
        }
        Ok(Self { data, entries })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn has(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    pub fn read(&self, name: &str) -> Result<Cow<'a, [u8]>> {
        let entry = self.entries.get(name).ok_or("the app lacks a file")?;
        let header = part(self.data, entry.place, 30)?;
        if word(header, 0)? != FILE || entry.size > LARGEST {
            return Err("a file in the app is damaged");
        }
        let start = entry.place + 30 + short(header, 26)? + short(header, 28)?;
        let data = part(self.data, start, entry.packed)?;
        if entry.is_packed {
            inflate::unpack(data, entry.size).map(Cow::Owned)
        } else {
            Ok(Cow::Borrowed(data))
        }
    }
}

//! What is in the folders of FAT and exFAT.

use super::names::{self, MOST_UNITS, Name, Short, UNITS};
use super::shape::{Kind, Medium};
use super::volume::{Chain, Volume};
use crate::abi::Error;
use crate::storage::unofs::{Entry, EntryKind, Path, is_same_name, is_valid_name};
use crate::util::calendar;

// What a file can be, in FAT and exFAT.
const HIDDEN: u8 = 1 << 1;
const SYSTEM: u8 = 1 << 2;
const LABEL: u8 = 1 << 3;
const FOLDER: u8 = 1 << 4;
/// Four of these at once mean that an entry has a part of a long name.
pub const LONG_NAME: u8 = 0x0F;

/// The first byte of an entry that is free. Zero is the same, and then all after
/// it are free too.
pub const DELETED: u8 = 0xE5;

/// More than any folder can have.
const MOST_PLACES: u64 = 1 << 21;

/// A file or folder.
#[derive(Clone, Copy)]
pub struct Item {
    pub name: Name,
    pub is_folder: bool,
    /// Windows does not show these.
    pub is_hidden: bool,
    pub size: u64,
    /// What comes after this many bytes was never written.
    pub written: u64,
    pub changed: u64,
    pub chain: Chain,
    /// The places of its first and last entry in the folder.
    pub first: u64,
    pub last: u64,
}

impl Item {
    pub const TOP: Self = Self {
        name: Name::EMPTY,
        is_folder: true,
        is_hidden: false,
        size: 0,
        written: 0,
        changed: 0,
        chain: Chain {
            first: 0,
            in_a_row: None,
        },
        first: 0,
        last: 0,
    };

    pub fn entry(&self) -> Entry {
        let kind = if self.is_folder {
            EntryKind::Folder
        } else {
            EntryKind::File
        };
        let mut entry = Entry::new(kind);
        if is_valid_name(self.name.as_str()) {
            entry = entry.with_name(self.name.as_str());
        }
        entry.size = self.size;
        entry.changed = self.changed;
        entry
    }
}

/// Two seconds are the smallest step in FAT.
pub fn read_time(date: u16, time: u16) -> u64 {
    let (date, time) = (u64::from(date), u64::from(time));
    let day = calendar::day_number(1980 + (date >> 9), date >> 5 & 0xF, date & 0x1F);
    let seconds = (time >> 11) * 3600 + (time >> 5 & 0x3F) * 60 + (time & 0x1F) * 2;
    day.map_or(0, |day| day * 86400 + seconds)
}

/// The date and time for an entry.
pub fn write_time(seconds: u64) -> (u16, u16) {
    let (year, month, day) = calendar::date_of(seconds / 86400);
    let rest = seconds % 86400;
    if !(1980..2108).contains(&year) {
        return (1 << 5 | 1, 0);
    }
    let date = (year - 1980) << 9 | month << 5 | day;
    let time = (rest / 3600) << 11 | (rest / 60 % 60) << 5 | (rest % 60 / 2);
    (date as u16, time as u16)
}

fn word(entry: &[u8; 32], at: usize) -> u16 {
    u16::from_le_bytes([entry[at], entry[at + 1]])
}

fn double(entry: &[u8; 32], at: usize) -> u32 {
    u32::from(word(entry, at)) | u32::from(word(entry, at + 2)) << 16
}

fn long(entry: &[u8; 32], at: usize) -> u64 {
    u64::from(double(entry, at)) | u64::from(double(entry, at + 4)) << 32
}

impl<M: Medium> Volume<M> {
    pub fn top(&self) -> Item {
        Item {
            chain: Chain::from(self.shape.top_cluster),
            ..Item::TOP
        }
    }

    /// The next file or folder at or after this place.
    pub fn next_item(&mut self, folder: Chain, place: u64) -> Result<Option<Item>, Error> {
        if self.shape.kind == Kind::ExFat {
            self.next_exfat_item(folder, place)
        } else {
            self.next_fat_item(folder, place)
        }
    }

    fn next_fat_item(&mut self, folder: Chain, start: u64) -> Result<Option<Item>, Error> {
        let mut units = [0; MOST_UNITS + UNITS];
        // Where the long name starts, the number of its next part, and its check.
        let mut long_name = None;
        for place in start..MOST_PLACES {
            let Some(entry) = self.read_entry(folder, place)? else {
                return Ok(None);
            };
            let (first, kind) = (entry[0], entry[11]);
            if first == 0 {
                return Ok(None);
            }
            if first == DELETED {
                long_name = None;
                continue;
            }
            if kind & 0x3F == LONG_NAME {
                const LAST: u8 = 1 << 6;
                let part = usize::from(first & !LAST);
                if first & LAST != 0 && (1..=MOST_UNITS.div_ceil(UNITS)).contains(&part) {
                    units[part * UNITS..].fill(0);
                    long_name = Some((place, part, entry[13]));
                }
                long_name = long_name
                    .filter(|&(_, next, check)| next == part && part > 0 && check == entry[13])
                    .map(|(start, _, check)| {
                        let to = &mut units[(part - 1) * UNITS..][..UNITS];
                        to.copy_from_slice(&names::units_of(&entry));
                        (start, part - 1, check)
                    });
                continue;
            }
            let short: Short = entry[..11].try_into().unwrap_or(*b"           ");
            let long_name = long_name
                .take()
                .filter(|&(_, left, check)| left == 0 && check == names::checksum(&short));
            if kind & LABEL != 0 || first == b'.' {
                continue;
            }
            let name = long_name.map(|_| {
                let end = units.iter().position(|&unit| unit == 0 || unit == 0xFFFF);
                Name::from_units(&units[..end.unwrap_or(units.len())])
            });
            // Nobody could tell names apart that are cut off.
            let name = name.filter(|name| name.is_whole && is_valid_name(name.as_str()));
            let is_large = self.shape.kind == Kind::Fat32;
            let high = if is_large { word(&entry, 20) } else { 0 };
            let is_folder = kind & FOLDER != 0;
            let size = if is_folder { 0 } else { double(&entry, 28) };
            return Ok(Some(Item {
                name: name.unwrap_or_else(|| Name::from_short(&short, entry[12])),
                is_folder,
                is_hidden: kind & (HIDDEN | SYSTEM) != 0,
                size: size.into(),
                written: size.into(),
                changed: read_time(word(&entry, 24), word(&entry, 22)),
                chain: Chain::from(u32::from(high) << 16 | u32::from(word(&entry, 26))),
                first: long_name.map_or(place, |(start, ..)| start),
                last: place,
            }));
        }
        Err(Error::Damaged)
    }

    fn next_exfat_item(&mut self, folder: Chain, start: u64) -> Result<Option<Item>, Error> {
        const FILE: u8 = 0x85;
        const CONTENTS: u8 = 0xC0;
        const NAME: u8 = 0xC1;
        const IN_A_ROW: u8 = 1 << 1;

        let mut place = start;
        while place < MOST_PLACES {
            let Some(file) = self.read_entry(folder, place)? else {
                return Ok(None);
            };
            if file[0] == 0 {
                return Ok(None);
            }
            let count = u64::from(file[1]);
            if file[0] != FILE || count < 2 {
                place += 1;
                continue;
            }
            let contents = self.read_entry(folder, place + 1)?;
            let contents = contents.filter(|entry| entry[0] == CONTENTS);
            let contents = contents.ok_or(Error::Damaged)?;
            let mut units = [0; MOST_UNITS];
            let length = usize::from(contents[3]);
            for (i, part) in units[..length].chunks_mut(15).enumerate() {
                let entry = self.read_entry(folder, place + 2 + i as u64)?;
                let entry = entry.filter(|entry| entry[0] == NAME && (i as u64) < count - 1);
                let entry = entry.ok_or(Error::Damaged)?;
                for (i, unit) in part.iter_mut().enumerate() {
                    *unit = word(&entry, 2 + i * 2);
                }
            }
            let kind = file[4];
            let is_folder = kind & FOLDER != 0;
            let size = long(&contents, 24);
            let clusters = size.div_ceil(self.shape.cluster_size());
            return Ok(Some(Item {
                name: Name::from_units(&units[..length]),
                is_folder,
                is_hidden: kind & (HIDDEN | SYSTEM) != 0,
                size: if is_folder { 0 } else { size },
                written: long(&contents, 8).min(size),
                changed: read_time(word(&file, 14), word(&file, 12)),
                chain: Chain {
                    first: double(&contents, 20),
                    in_a_row: (contents[1] & IN_A_ROW != 0)
                        .then(|| u32::try_from(clusters).unwrap_or(u32::MAX)),
                },
                first: place,
                last: place + count,
            }));
        }
        Err(Error::Damaged)
    }

    /// Finds something by its name.
    pub fn look_up(&mut self, folder: Chain, name: &str) -> Result<Option<Item>, Error> {
        let mut place = 0;
        while let Some(item) = self.next_item(folder, place)? {
            if is_same_name(item.name.as_str(), name) {
                self.check(&item)?;
                return Ok(Some(item));
            }
            place = item.last + 1;
        }
        Ok(None)
    }

    /// Refuses what would lead to the wrong place. A folder without clusters
    /// would look like the top one.
    fn check(&self, item: &Item) -> Result<(), Error> {
        let is_empty = item.chain.first == 0 && item.size == 0 && !item.is_folder;
        let is_fine = is_empty || self.shape.has(item.chain.first);
        if is_fine { Ok(()) } else { Err(Error::Damaged) }
    }

    pub fn find(&mut self, path: &Path) -> Result<Item, Error> {
        let mut item = self.top();
        for name in path.names() {
            if !item.is_folder {
                return Err(Error::NotAFolder);
            }
            item = self.look_up(item.chain, name)?.ok_or(Error::NotFound)?;
        }
        Ok(item)
    }

    /// Reads a part of a file, as `files::read` does.
    pub fn read(&mut self, item: &Item, offset: u64, buffer: &mut [u8]) -> Result<usize, Error> {
        if item.is_folder {
            return Err(Error::IsAFolder);
        }
        let left = item.size.saturating_sub(offset);
        let count = left.min(buffer.len() as u64) as usize;
        let written = item.written.saturating_sub(offset).min(count as u64) as usize;
        let (data, rest) = buffer[..count].split_at_mut(written);
        self.read_data(item.chain, offset, data)?;
        rest.fill(0);
        Ok(count)
    }

    /// What the person called the stick.
    pub fn label(&mut self) -> Result<Option<Name>, Error> {
        const EXFAT_LABEL: u8 = 0x83;
        let top = self.top().chain;
        for place in 0..MOST_PLACES {
            let Some(entry) = self.read_entry(top, place)?.filter(|entry| entry[0] != 0) else {
                break;
            };
            if self.shape.kind == Kind::ExFat {
                if entry[0] == EXFAT_LABEL {
                    let mut units = [0; 11];
                    for (i, unit) in units.iter_mut().enumerate() {
                        *unit = word(&entry, 2 + i * 2);
                    }
                    let length = usize::from(entry[1]).min(units.len());
                    return Ok(Some(Name::from_units(&units[..length])));
                }
            } else if entry[0] != DELETED && entry[11] & 0x3F != LONG_NAME && entry[11] & LABEL != 0
            {
                let end = entry[..11].iter().rposition(|&byte| byte != b' ');
                let label = &entry[..end.map_or(0, |end| end + 1)];
                let character = |&byte: &u8| match byte {
                    0x20..0x7F => char::from(byte),
                    _ => '_',
                };
                return Ok(Some(Name::new(label.iter().map(character))));
            }
        }
        Ok(None)
    }

    /// How much fits, and how much of that is free, in bytes.
    pub fn space(&mut self) -> Result<(u64, u64), Error> {
        let free = match self.shape.kind {
            Kind::ExFat => self.count_free_in_bitmap()?,
            _ => self.count_free()?,
        };
        let size = self.shape.cluster_size();
        let total = u64::from(self.shape.cluster_count) * size;
        Ok((total, u64::from(free) * size))
    }

    /// In exFAT, a file has one bit for each cluster.
    fn count_free_in_bitmap(&mut self) -> Result<u32, Error> {
        const BITMAP: u8 = 0x81;
        if let Some(free) = self.free {
            return Ok(free);
        }
        let top = self.top().chain;
        let mut place = 0;
        let bitmap = loop {
            let entry = self.read_entry(top, place)?;
            let entry = entry.filter(|entry| entry[0] != 0).ok_or(Error::Damaged)?;
            if entry[0] == BITMAP {
                break Chain::from(double(&entry, 20));
            }
            place += 1;
        };
        let mut used = 0;
        let mut buffer = [0; 4096];
        let size = self.shape.cluster_count.div_ceil(8);
        for at in (0..size).step_by(buffer.len()) {
            let part = &mut buffer[..((size - at) as usize).min(4096)];
            self.read_data(bitmap, at.into(), part)?;
            used += part.iter().map(|byte| byte.count_ones()).sum::<u32>();
        }
        let free = self.shape.cluster_count.saturating_sub(used);
        self.free = Some(free);
        Ok(free)
    }
}

//! Adds partitions to the table of a disk that already has some. Nothing here
//! changes, moves or removes one that is there.

use crate::abi::Error;
use crate::drivers::disk::{TableHeader, parse_header, u32_at, u64_at};
use crate::storage::fat::Medium;
use crate::util::checksum::checksum;
use crate::util::random;

/// All tables have this many entries of this size, so others are left alone.
const ENTRY_SIZE: usize = 128;
const ENTRIES_SIZE: usize = 128 * ENTRY_SIZE;
const HEADER_SIZE: usize = 512;
/// Partitions start at multiples of this, because that is best for all disks.
const STEP: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// There is nothing on the disk at all.
    Blank,
    Good,
    /// There are partitions, but not in the kind of table that UEFI needs.
    Other,
    /// Something is wrong, so there is no telling what is where.
    Damaged,
}

/// Some sectors in a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub first: u64,
    pub sectors: u64,
}

#[derive(Clone, Copy)]
pub struct Partition {
    pub kind: [u8; 16],
    pub id: [u8; 16],
    pub range: Range,
    /// Counted from one, as boot entries do it.
    pub number: u32,
    pub is_named: bool,
}

pub struct Table {
    header: [u8; HEADER_SIZE],
    entries: [u8; ENTRIES_SIZE],
    /// Where the copy of the entries is, close to the end.
    copy_entries: u64,
    first_usable: u64,
    last_usable: u64,
    sectors: u64,
    sector_size: usize,
    is_new: bool,
}

impl Table {
    pub const EMPTY: Self = Self {
        header: [0; HEADER_SIZE],
        entries: [0; ENTRIES_SIZE],
        copy_entries: 0,
        first_usable: 0,
        last_usable: 0,
        sectors: 0,
        sector_size: 512,
        is_new: false,
    };

    /// Reads and checks everything, also the copy of the table.
    pub fn read(&mut self, disk: &mut impl Medium) -> Result<State, Error> {
        *self = Self::EMPTY;
        self.sectors = disk.sectors();
        self.sector_size = disk.sector_size();
        if self.sectors < 8 * STEP / self.sector_size as u64 {
            return Ok(State::Damaged);
        }
        let mut buffer = [0; 4096];
        let first = &mut buffer[..self.sector_size];
        disk.read(0, first)?;
        if first[510..512] != [0x55, 0xAA] {
            return self.look_for_nothing(disk);
        }
        // Without this table, all partitions are listed here. Some disks have
        // them in both, and then changing one of them makes a mess.
        const NEW_TABLE: u8 = 0xEE;
        let kinds = [0, 1, 2, 3].map(|i| first[446 + 16 * i + 4]);
        let is_new = kinds.contains(&NEW_TABLE);
        if !is_new || kinds.iter().any(|&kind| kind != 0 && kind != NEW_TABLE) {
            return Ok(State::Other);
        }

        let last = self.sectors - 1;
        disk.read(last, &mut buffer[..self.sector_size])?;
        let copy = parse_header(&buffer, last, self.sectors);
        let copy_first = u64_at(&buffer, 32);
        let copy_id: [u8; 16] = buffer[56..72].try_into().unwrap_or_default();
        disk.read(1, &mut buffer[..self.sector_size])?;
        let header = parse_header(&buffer, 1, self.sectors);
        self.header.copy_from_slice(&buffer[..HEADER_SIZE]);
        let (Some(header), Some(copy)) = (header, copy) else {
            return Ok(State::Damaged);
        };
        let same = TableHeader {
            entries: header.entries,
            ..copy
        };
        let table_sectors = self.table_sectors();
        let is_sane = same == header
            && copy_first == 1
            && u64_at(&self.header, 32) == last
            && self.header[56..72] == copy_id
            && header.entry_size == ENTRY_SIZE
            && header.entry_count * ENTRY_SIZE == ENTRIES_SIZE
            && header.entries >= 2
            && header.entries.saturating_add(table_sectors) <= header.first_usable
            && copy.entries > header.last_usable
            && copy.entries.saturating_add(table_sectors) <= last;
        if !is_sane {
            return Ok(State::Damaged);
        }
        // The copy first, so that the main one is what stays.
        for start in [copy.entries, header.entries] {
            self.read_entries(disk, start)?;
            if checksum(&self.entries) != header.entries_checksum {
                return Ok(State::Damaged);
            }
        }
        self.copy_entries = copy.entries;
        self.first_usable = header.first_usable;
        self.last_usable = header.last_usable;
        Ok(if self.has_sane_partitions() {
            State::Good
        } else {
            State::Damaged
        })
    }

    fn table_sectors(&self) -> u64 {
        (ENTRIES_SIZE / self.sector_size) as u64
    }

    fn read_entries(&mut self, disk: &mut impl Medium, start: u64) -> Result<(), Error> {
        for (i, part) in self.entries.chunks_mut(4096).enumerate() {
            disk.read(start + (i * 4096 / self.sector_size) as u64, part)?;
        }
        Ok(())
    }

    /// A disk without a table can still have something on it, such as one large
    /// file system. Only zeros at the start and the end mean that it is new.
    fn look_for_nothing(&mut self, disk: &mut impl Medium) -> Result<State, Error> {
        let mut buffer = [0; 4096];
        let step = (buffer.len() / self.sector_size) as u64;
        let end = self.sectors / step * step;
        let blocks = STEP / buffer.len() as u64;
        for block in 0..blocks {
            for sector in [block * step, end - (block + 1) * step] {
                disk.read(sector, &mut buffer)?;
                if buffer.iter().any(|&byte| byte != 0) {
                    return Ok(State::Other);
                }
            }
        }
        let table = self.table_sectors();
        self.is_new = true;
        self.first_usable = 2 + table;
        self.last_usable = self.sectors - table - 2;
        self.copy_entries = self.sectors - table - 1;
        self.header[..8].copy_from_slice(b"EFI PART");
        self.header[10] = 1;
        self.header[12] = 92;
        self.header[40..48].copy_from_slice(&self.first_usable.to_le_bytes());
        self.header[48..56].copy_from_slice(&self.last_usable.to_le_bytes());
        self.header[56..72].copy_from_slice(&new_id());
        self.header[72] = 2;
        self.header[80] = (ENTRIES_SIZE / ENTRY_SIZE) as u8;
        self.header[84] = ENTRY_SIZE as u8;
        Ok(State::Blank)
    }

    pub fn partitions(&self, name: &str) -> impl Iterator<Item = Partition> {
        let name = name_field(name);
        let entries = self.entries.as_chunks::<ENTRY_SIZE>().0.iter().zip(1..);
        entries.filter_map(move |(entry, number)| {
            let (first, last) = (u64_at(entry, 32), u64_at(entry, 40));
            let kind: [u8; 16] = entry[..16].try_into().ok()?;
            (kind != [0; 16]).then(|| Partition {
                kind,
                id: entry[16..32].try_into().unwrap_or_default(),
                range: Range {
                    first,
                    sectors: last.wrapping_sub(first).wrapping_add(1),
                },
                number,
                is_named: entry[56..] == name,
            })
        })
    }

    /// Partitions must not overlap, or reach out of the disk.
    fn has_sane_partitions(&self) -> bool {
        let ranges = || self.partitions("").map(|partition| partition.range);
        ranges().enumerate().all(|(i, a)| {
            let is_inside = a.first >= self.first_usable
                && a.sectors > 0
                && a.first
                    .checked_add(a.sectors)
                    .is_some_and(|end| end <= self.last_usable + 1);
            is_inside
                && ranges()
                    .take(i)
                    .all(|b| a.first >= b.first + b.sectors || b.first >= a.first + a.sectors)
        })
    }

    /// The largest space that belongs to no partition.
    pub fn largest_gap(&self) -> Range {
        let step = STEP / self.sector_size as u64;
        let ends = self.partitions("").map(|p| p.range.first + p.range.sectors);
        let starts = ends.chain([self.first_usable]);
        let gaps = starts.map(|start| {
            let after = self.partitions("").map(|partition| partition.range.first);
            let end = after.filter(|&first| first >= start).min();
            let end = end.unwrap_or(self.last_usable + 1) / step * step;
            let first = start.next_multiple_of(step);
            Range {
                first,
                sectors: end.saturating_sub(first),
            }
        });
        let largest = gaps.max_by_key(|gap| gap.sectors);
        largest.unwrap_or(Range {
            first: 0,
            sectors: 0,
        })
    }

    /// Adds a partition, but only in memory. It has to be in a gap.
    pub fn add(&mut self, kind: [u8; 16], range: Range, name: &str) -> Result<Partition, Error> {
        let mut entries = self.entries.as_chunks::<ENTRY_SIZE>().0.iter();
        let place = entries
            .position(|entry| entry[..16] == [0; 16])
            .ok_or(Error::Full)?;
        let id = new_id();
        let last = range.first + range.sectors - 1;
        let entry = &mut self.entries[place * ENTRY_SIZE..][..ENTRY_SIZE];
        entry[..16].copy_from_slice(&kind);
        entry[16..32].copy_from_slice(&id);
        entry[32..40].copy_from_slice(&range.first.to_le_bytes());
        entry[40..48].copy_from_slice(&last.to_le_bytes());
        entry[48..56].fill(0);
        entry[56..].copy_from_slice(&name_field(name));
        if !self.has_sane_partitions() {
            self.entries[place * ENTRY_SIZE..][..ENTRY_SIZE].fill(0);
            return Err(Error::BadArgument);
        }
        Ok(Partition {
            kind,
            id,
            range,
            number: place as u32 + 1,
            is_named: true,
        })
    }

    /// Writes the table. If the power fails before the main one is complete, the
    /// firmware and other systems use the copy, or still the old main one.
    pub fn write(&mut self, disk: &mut impl Medium) -> Result<(), Error> {
        let (last, main_entries) = (self.sectors - 1, u64_at(&self.header, 72));
        self.write_one(disk, last, 1, self.copy_entries)?;
        self.write_one(disk, 1, last, main_entries)?;
        if self.is_new {
            // Tells old systems that the disk is in use.
            let mut first = [0; 4096];
            first[446..462]
                .copy_from_slice(&[0, 0, 2, 0, 0xEE, 0xFF, 0xFF, 0xFF, 1, 0, 0, 0, 0, 0, 0, 0]);
            let size = u32::try_from(last).unwrap_or(u32::MAX);
            first[458..462].copy_from_slice(&size.to_le_bytes());
            first[510..512].copy_from_slice(&[0x55, 0xAA]);
            disk.write(0, &first[..self.sector_size])?;
            disk.flush()?;
        }
        Ok(())
    }

    fn write_one(
        &self,
        disk: &mut impl Medium,
        own: u64,
        other: u64,
        entries: u64,
    ) -> Result<(), Error> {
        for (i, part) in self.entries.chunks(4096).enumerate() {
            disk.write(entries + (i * 4096 / self.sector_size) as u64, part)?;
        }
        let mut sector = [0; 4096];
        let header = &mut sector[..HEADER_SIZE];
        header.copy_from_slice(&self.header);
        header[24..32].copy_from_slice(&own.to_le_bytes());
        header[32..40].copy_from_slice(&other.to_le_bytes());
        header[72..80].copy_from_slice(&entries.to_le_bytes());
        header[88..92].copy_from_slice(&checksum(&self.entries).to_le_bytes());
        header[16..20].fill(0);
        let size = u32_at(header, 12) as usize;
        let sum = checksum(&header[..size]);
        header[16..20].copy_from_slice(&sum.to_le_bytes());
        disk.write(own, &sector[..self.sector_size])?;
        disk.flush()
    }
}

/// A random number that nothing else has, marked as such.
fn new_id() -> [u8; 16] {
    let mut id = [0; 16];
    random::fill(&mut id);
    id[7] = id[7] & 0x0F | 0x40;
    id[8] = id[8] & 0x3F | 0x80;
    id
}

/// A name as it is in an entry.
fn name_field(name: &str) -> [u8; 72] {
    let mut field = [0; 72];
    for (to, unit) in field.as_chunks_mut().0.iter_mut().zip(name.encode_utf16()) {
        *to = unit.to_le_bytes();
    }
    field
}

//! The numbers in the first sector, which say where everything is on a FAT or
//! exFAT partition.

use crate::abi::Error;

/// The largest sectors that there are.
pub const MOST_SECTOR: usize = 4096;

/// The sectors of a partition.
pub trait Medium {
    fn sector_size(&self) -> usize;
    fn sectors(&self) -> u64;
    /// Reads whole sectors, at most 4096 bytes.
    fn read(&mut self, sector: u64, buffer: &mut [u8]) -> Result<(), Error>;
    fn write(&mut self, sector: u64, data: &[u8]) -> Result<(), Error>;
    /// Everything that was written is safe when this returns.
    fn flush(&mut self) -> Result<(), Error>;
}

impl<M: Medium> Medium for &mut M {
    fn sector_size(&self) -> usize {
        (**self).sector_size()
    }

    fn sectors(&self) -> u64 {
        (**self).sectors()
    }

    fn read(&mut self, sector: u64, buffer: &mut [u8]) -> Result<(), Error> {
        (**self).read(sector, buffer)
    }

    fn write(&mut self, sector: u64, data: &[u8]) -> Result<(), Error> {
        (**self).write(sector, data)
    }

    fn flush(&mut self) -> Result<(), Error> {
        (**self).flush()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fat12,
    Fat16,
    Fat32,
    ExFat,
}

/// The numbers from the first sector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub kind: Kind,
    pub sector_size: usize,
    pub cluster_sectors: u64,
    pub table_start: u64,
    pub table_sectors: u64,
    pub table_copies: u64,
    /// The top folder of the oldest kinds is not in a cluster.
    pub top_start: u64,
    pub top_sectors: u64,
    /// The one of the others is.
    pub top_cluster: u32,
    pub data_start: u64,
    pub cluster_count: u32,
    /// Has a guess of how many clusters are free. Zero if there is none.
    pub info_sector: u64,
    /// Something that this kernel does not know how to change safely.
    pub is_read_only: bool,
}

fn word(data: &[u8], at: usize) -> u64 {
    u16::from_le_bytes([data[at], data[at + 1]]).into()
}

fn double(data: &[u8], at: usize) -> u64 {
    word(data, at) | word(data, at + 2) << 16
}

impl Shape {
    /// Checks everything, because sticks can have anything on them. Returns
    /// nothing if this is not FAT or exFAT.
    pub fn new(first: &[u8], sectors: u64) -> Option<Self> {
        if first.len() < 512 || first[510..512] != [0x55, 0xAA] {
            return None;
        }
        let shape = if &first[3..11] == b"EXFAT   " {
            Self::new_exfat(first)?
        } else {
            Self::new_fat(first)?
        };
        let end = u64::from(shape.cluster_count) * shape.cluster_sectors + shape.data_start;
        let table_size = shape.table_sectors * shape.sector_size as u64;
        let entries = u64::from(shape.cluster_count) + 2;
        let table_needed = match shape.kind {
            Kind::Fat12 => (entries * 3).div_ceil(2),
            Kind::Fat16 => entries * 2,
            Kind::Fat32 | Kind::ExFat => entries * 4,
        };
        let is_sane = shape.table_start > 0
            && shape.table_start + shape.table_sectors * shape.table_copies <= shape.data_start
            && table_size >= table_needed
            && end <= sectors
            && (shape.top_cluster == 0 || shape.has(shape.top_cluster));
        is_sane.then_some(shape)
    }

    fn new_fat(first: &[u8]) -> Option<Self> {
        let sector_size = word(first, 11) as usize;
        let cluster_sectors = u64::from(first[13]);
        let table_start = word(first, 14);
        let table_copies = u64::from(first[16]);
        let top_entries = word(first, 17);
        let either = |small: u64, large: u64| if small == 0 { large } else { small };
        let sectors = either(word(first, 19), double(first, 32));
        let table_sectors = either(word(first, 22), double(first, 36));
        if !matches!(sector_size, 512 | 1024 | 2048 | 4096)
            || !cluster_sectors.is_power_of_two()
            || !(1..=2).contains(&table_copies)
            || table_sectors == 0
        {
            return None;
        }
        let top_start = table_start + table_copies * table_sectors;
        let top_sectors = (top_entries * 32).div_ceil(sector_size as u64);
        let data_start = top_start + top_sectors;
        let cluster_count = sectors.checked_sub(data_start)? / cluster_sectors;
        let kind = match cluster_count {
            0..4085 => Kind::Fat12,
            4085..65525 => Kind::Fat16,
            65525..0x0FFF_FFF5 => Kind::Fat32,
            _ => return None,
        };
        let is_large = kind == Kind::Fat32;
        if cluster_count == 0
            || is_large != (top_entries == 0)
            || is_large != (word(first, 22) == 0)
        {
            return None;
        }
        /// Only one of the tables counts.
        const NOT_THE_SAME: u64 = 1 << 7;
        Some(Self {
            kind,
            sector_size,
            cluster_sectors,
            table_start,
            table_sectors,
            table_copies,
            top_start,
            top_sectors,
            top_cluster: if is_large {
                double(first, 44) as u32
            } else {
                0
            },
            data_start,
            cluster_count: cluster_count as u32,
            info_sector: if is_large { word(first, 48) } else { 0 },
            is_read_only: is_large && (word(first, 40) & NOT_THE_SAME != 0 || word(first, 42) != 0),
        })
    }

    fn new_exfat(first: &[u8]) -> Option<Self> {
        let (sector_shift, cluster_shift) = (first[108], first[109]);
        if !(9..=12).contains(&sector_shift) || cluster_shift > 25 - sector_shift || first[110] != 1
        {
            return None;
        }
        let shape = Self {
            kind: Kind::ExFat,
            sector_size: 1 << sector_shift,
            cluster_sectors: 1 << cluster_shift,
            table_start: double(first, 80),
            table_sectors: double(first, 84),
            table_copies: 1,
            top_start: 0,
            top_sectors: 0,
            top_cluster: double(first, 96) as u32,
            data_start: double(first, 88),
            cluster_count: double(first, 92) as u32,
            info_sector: 0,
            is_read_only: true,
        };
        (shape.cluster_count < 0xFFFF_FFF5 && shape.top_cluster != 0).then_some(shape)
    }

    /// Is this the number of a cluster? They start at two.
    pub fn has(&self, cluster: u32) -> bool {
        cluster >= 2 && cluster - 2 < self.cluster_count
    }

    pub fn cluster_size(&self) -> u64 {
        self.cluster_sectors * self.sector_size as u64
    }
}

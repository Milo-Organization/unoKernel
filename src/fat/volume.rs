//! The clusters that a FAT or exFAT partition is cut into. A table says for each
//! of them which one comes next.

use super::shape::{Kind, MOST_SECTOR, Medium, Shape};
use crate::abi::Error;

fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

/// Clusters that belong together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chain {
    /// Zero for the top folder of the oldest kinds, or if there are none.
    pub first: u32,
    /// They follow each other, and the table says nothing about them. Then this
    /// is how many there are.
    pub in_a_row: Option<u32>,
}

impl Chain {
    pub fn from(first: u32) -> Self {
        Self {
            first,
            in_a_row: None,
        }
    }
}

/// What the table says about a cluster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Free,
    Cluster(u32),
    End,
}

/// What was used last.
struct Cache {
    sector: Option<u64>,
    has_changed: bool,
    data: [u8; MOST_SECTOR],
}

impl Cache {
    const EMPTY: Self = Self {
        sector: None,
        has_changed: false,
        data: [0; MOST_SECTOR],
    };
}

pub struct Volume<M> {
    pub medium: M,
    pub shape: Shape,
    /// A part of the table, whose first sector is counted from the start of it.
    /// Changes are collected.
    table: Cache,
    /// A sector of a folder. Changes to it are written at once.
    folder: Cache,
    /// Where the last searches in a chain have ended: the first cluster, how many
    /// come after it, and the cluster that was found.
    found: [(u32, u64, u32); 2],
    /// Where to look for a free cluster.
    pub hint: u32,
    /// How many are free, if someone has counted.
    pub free: Option<u32>,
}

impl<M: Medium> Volume<M> {
    /// Returns nothing if there is something else on the partition.
    pub fn open(mut medium: M) -> Result<Option<Self>, Error> {
        let mut first = [0; MOST_SECTOR];
        let sector_size = medium.sector_size();
        medium.read(0, &mut first[..sector_size])?;
        let shape = Shape::new(&first[..sector_size], medium.sectors());
        let shape = shape.filter(|shape| shape.sector_size == sector_size);
        let mut volume = shape.map(|shape| Self {
            medium,
            shape,
            table: Cache::EMPTY,
            folder: Cache::EMPTY,
            found: [(0, 0, 0); 2],
            hint: 2,
            free: None,
        });
        if let Some(volume) = &mut volume {
            // Counting takes seconds on large sticks. This only gets shown, so it
            // does no harm if someone else has left a wrong number.
            let known = volume.with_info(|info| u32_at(info, 488))?;
            let most = volume.shape.cluster_count;
            volume.free = known.filter(|&free| free <= most);
        }
        Ok(volume)
    }

    /// Hands out the sector that says how much is free, if there is one.
    pub fn with_info<R>(
        &mut self,
        action: impl FnOnce(&mut [u8]) -> R,
    ) -> Result<Option<R>, Error> {
        let sector = self.shape.info_sector;
        if sector == 0 || sector >= self.shape.table_start {
            return Ok(None);
        }
        let mut data = [0; MOST_SECTOR];
        let data = &mut data[..self.shape.sector_size];
        self.medium.read(sector, data)?;
        if data[..4] != *b"RRaA" || data[484..488] != *b"rrAa" {
            return Ok(None);
        }
        let old: [u8; 8] = data[488..496].try_into().unwrap_or_default();
        let result = action(data);
        if data[488..496] != old {
            self.medium.write(sector, data)?;
        }
        Ok(Some(result))
    }

    /// Finds the byte in the table where the entry of a cluster starts, and says
    /// how many bytes it touches.
    fn table_place(&self, cluster: u32) -> (u64, usize) {
        let cluster = u64::from(cluster);
        match self.shape.kind {
            Kind::Fat12 => (cluster + cluster / 2, 2),
            Kind::Fat16 => (cluster * 2, 2),
            Kind::Fat32 | Kind::ExFat => (cluster * 4, 4),
        }
    }

    /// Loads the part of the table that has this byte. The larger the parts are,
    /// the faster it is to go through all of it.
    fn table_byte(&mut self, at: u64) -> Result<&mut u8, Error> {
        let part = at / MOST_SECTOR as u64 * (MOST_SECTOR / self.shape.sector_size) as u64;
        if self.table.sector != Some(part) {
            self.save_table()?;
            self.table.sector = None;
            let size = self.table_part_size(part);
            let sector = self.shape.table_start + part;
            self.medium.read(sector, &mut self.table.data[..size])?;
            self.table.sector = Some(part);
        }
        Ok(&mut self.table.data[(at % MOST_SECTOR as u64) as usize])
    }

    /// The last part can be smaller.
    fn table_part_size(&self, part: u64) -> usize {
        let left = (self.shape.table_sectors - part) * self.shape.sector_size as u64;
        left.min(MOST_SECTOR as u64) as usize
    }

    /// Writes the changes to the table, into all of its copies.
    pub fn save_table(&mut self) -> Result<(), Error> {
        let Some(part) = self.table.sector.filter(|_| self.table.has_changed) else {
            return Ok(());
        };
        let data = &self.table.data[..self.table_part_size(part)];
        for copy in 0..self.shape.table_copies {
            let start = self.shape.table_start + copy * self.shape.table_sectors;
            self.medium.write(start + part, data)?;
        }
        self.table.has_changed = false;
        Ok(())
    }

    /// Everything until now is on the disk when this returns, so what comes next
    /// can rely on it.
    pub fn save(&mut self) -> Result<(), Error> {
        self.save_table()?;
        self.medium.flush()
    }

    /// Forgets what is in memory, after something went wrong.
    pub fn forget(&mut self) {
        self.table = Cache::EMPTY;
        self.folder = Cache::EMPTY;
        self.found = [(0, 0, 0); 2];
        self.free = None;
    }

    fn raw_entry(&mut self, cluster: u32) -> Result<u32, Error> {
        if !self.shape.has(cluster) {
            return Err(Error::Damaged);
        }
        let (start, count) = self.table_place(cluster);
        let mut value = 0;
        for i in 0..count {
            value |= u32::from(*self.table_byte(start + i as u64)?) << (8 * i);
        }
        Ok(value)
    }

    pub fn next(&mut self, cluster: u32) -> Result<Next, Error> {
        let raw = self.raw_entry(cluster)?;
        let (value, first_end) = match self.shape.kind {
            Kind::Fat12 if cluster % 2 == 1 => (raw >> 4, 0xFF8),
            Kind::Fat12 => (raw & 0xFFF, 0xFF8),
            Kind::Fat16 => (raw, 0xFFF8),
            Kind::Fat32 => (raw & 0x0FFF_FFFF, 0x0FFF_FFF8),
            Kind::ExFat => (raw, 0xFFFF_FFF8),
        };
        match value {
            0 => Ok(Next::Free),
            _ if value >= first_end => Ok(Next::End),
            _ if self.shape.has(value) => Ok(Next::Cluster(value)),
            // This one is broken, or the table is.
            _ => Err(Error::Damaged),
        }
    }

    pub fn is_free(&mut self, cluster: u32) -> Result<bool, Error> {
        match self.next(cluster) {
            // Broken clusters are not free, but no reason to stop either.
            Err(Error::Damaged) => Ok(false),
            next => Ok(next? == Next::Free),
        }
    }

    pub fn set_next(&mut self, cluster: u32, next: Next) -> Result<(), Error> {
        let raw = self.raw_entry(cluster)?;
        let value = match next {
            Next::Free => 0,
            Next::Cluster(next) => next,
            Next::End => 0x0FFF_FFFF,
        };
        let value = match self.shape.kind {
            // Two entries share three bytes.
            Kind::Fat12 if cluster % 2 == 1 => raw & 0xF | value << 4,
            Kind::Fat12 => raw & 0xF000 | value & 0xFFF,
            Kind::Fat16 => value,
            // The highest four bits belong to nobody.
            Kind::Fat32 => raw & 0xF000_0000 | value,
            Kind::ExFat => return Err(Error::ReadOnly),
        };
        let (start, count) = self.table_place(cluster);
        for (i, byte) in value.to_le_bytes().into_iter().take(count).enumerate() {
            let place = self.table_byte(start + i as u64)?;
            let has_changed = *place != byte;
            *place = byte;
            self.table.has_changed |= has_changed;
        }
        // Longer chains still start in the same way. Others do not.
        if next == Next::Free {
            self.found = [(0, 0, 0); 2];
        }
        Ok(())
    }

    /// The cluster that comes a number of steps after the first one, or nothing
    /// if the chain is shorter.
    pub fn cluster_at(&mut self, chain: Chain, steps: u64) -> Result<Option<u32>, Error> {
        if chain.first == 0 {
            return Ok(None);
        }
        if let Some(count) = chain.in_a_row {
            let cluster = chain.first.saturating_add(steps as u32);
            let is_in = steps < u64::from(count);
            return match is_in {
                true if !self.shape.has(cluster) => Err(Error::Damaged),
                _ => Ok(is_in.then_some(cluster)),
            };
        }
        // Reading on should not start over every time.
        let known = self
            .found
            .iter()
            .position(|&(first, at, _)| first == chain.first && at <= steps);
        let (mut at, mut cluster) =
            known.map_or((0, chain.first), |i| (self.found[i].1, self.found[i].2));
        if !self.shape.has(cluster) || steps > self.shape.cluster_count.into() {
            return Err(Error::Damaged);
        }
        while at < steps {
            match self.next(cluster)? {
                Next::Cluster(next) => cluster = next,
                Next::End => return Ok(None),
                Next::Free => return Err(Error::Damaged),
            }
            at += 1;
        }
        self.found[..=known.unwrap_or(1)].rotate_right(1);
        self.found[0] = (chain.first, steps, cluster);
        Ok(Some(cluster))
    }

    pub fn first_sector(&self, cluster: u32) -> u64 {
        self.shape.data_start + u64::from(cluster - 2) * self.shape.cluster_sectors
    }

    /// Finds a sector of a file or folder.
    fn sector_at(&mut self, chain: Chain, sector: u64) -> Result<Option<u64>, Error> {
        if chain.first == 0 {
            let is_in = sector < self.shape.top_sectors;
            return Ok(is_in.then_some(self.shape.top_start + sector));
        }
        let per_cluster = self.shape.cluster_sectors;
        let cluster = self.cluster_at(chain, sector / per_cluster)?;
        Ok(cluster.map(|cluster| self.first_sector(cluster) + sector % per_cluster))
    }

    /// Reads a part of a file or folder. All of it has to be there.
    pub fn read_data(&mut self, chain: Chain, at: u64, data: &mut [u8]) -> Result<(), Error> {
        let size = self.shape.sector_size;
        let (mut sector, mut skip) = (at / size as u64, (at % size as u64) as usize);
        let mut data = data;
        let mut buffer = [0; MOST_SECTOR];
        while !data.is_empty() {
            // As much at once as there is in a row.
            let in_cluster = self.shape.cluster_sectors - sector % self.shape.cluster_sectors;
            let wanted = (skip + data.len()).div_ceil(size) as u64;
            let count = wanted.min(in_cluster).min((MOST_SECTOR / size) as u64);
            let start = self.sector_at(chain, sector)?.ok_or(Error::Damaged)?;
            let buffer = &mut buffer[..count as usize * size];
            self.medium.read(start, buffer)?;
            let (part, rest) = data.split_at_mut(data.len().min(buffer.len() - skip));
            part.copy_from_slice(&buffer[skip..][..part.len()]);
            (data, sector, skip) = (rest, sector + count, 0);
        }
        Ok(())
    }

    /// The same for writing.
    pub fn write_data(&mut self, chain: Chain, at: u64, data: &[u8]) -> Result<(), Error> {
        let size = self.shape.sector_size;
        let (mut sector, mut skip) = (at / size as u64, (at % size as u64) as usize);
        let mut data = data;
        let mut buffer = [0; MOST_SECTOR];
        while !data.is_empty() {
            let in_cluster = self.shape.cluster_sectors - sector % self.shape.cluster_sectors;
            let wanted = (skip + data.len()).div_ceil(size) as u64;
            let count = wanted.min(in_cluster).min((MOST_SECTOR / size) as u64);
            let start = self.sector_at(chain, sector)?.ok_or(Error::Damaged)?;
            let buffer = &mut buffer[..count as usize * size];
            let (part, rest) = data.split_at(data.len().min(buffer.len() - skip));
            if skip != 0 || part.len() != buffer.len() {
                self.medium.read(start, buffer)?;
            }
            buffer[skip..][..part.len()].copy_from_slice(part);
            self.medium.write(start, buffer)?;
            (data, sector, skip) = (rest, sector + count, 0);
        }
        Ok(())
    }

    /// Reads one of the 32-byte entries of a folder, or nothing at its end.
    pub fn read_entry(&mut self, folder: Chain, place: u64) -> Result<Option<[u8; 32]>, Error> {
        let Some(at) = self.load_folder(folder, place)? else {
            return Ok(None);
        };
        Ok(self.folder.data[at..at + 32].try_into().ok())
    }

    /// Changes an entry that is there.
    pub fn write_entry(
        &mut self,
        folder: Chain,
        place: u64,
        entry: &[u8; 32],
    ) -> Result<(), Error> {
        let at = self.load_folder(folder, place)?.ok_or(Error::Damaged)?;
        self.folder.data[at..at + 32].copy_from_slice(entry);
        let sector = self.folder.sector.take().ok_or(Error::Damaged)?;
        let data = &self.folder.data[..self.shape.sector_size];
        self.medium.write(sector, data)?;
        self.folder.sector = Some(sector);
        Ok(())
    }

    fn load_folder(&mut self, folder: Chain, place: u64) -> Result<Option<usize>, Error> {
        let size = self.shape.sector_size;
        let at = place * 32;
        let Some(sector) = self.sector_at(folder, at / size as u64)? else {
            return Ok(None);
        };
        if self.folder.sector != Some(sector) {
            self.folder.sector = None;
            self.medium.read(sector, &mut self.folder.data[..size])?;
            self.folder.sector = Some(sector);
        }
        Ok(Some((at % size as u64) as usize))
    }

    /// Fills a cluster that nobody uses yet with zeros.
    pub fn clear_cluster(&mut self, cluster: u32) -> Result<(), Error> {
        let size = self.shape.sector_size;
        let zeros = [0; MOST_SECTOR];
        for sector in 0..self.shape.cluster_sectors {
            let sector = self.first_sector(cluster) + sector;
            self.medium.write(sector, &zeros[..size])?;
        }
        self.folder.sector = None;
        Ok(())
    }

    /// Finds free clusters, connects them, and returns the first one. If there
    /// are not enough, everything stays as it was.
    pub fn allocate(&mut self, count: u64) -> Result<u32, Error> {
        let (mut first, mut last) = (0, 0);
        let mut result = Ok(());
        for _ in 0..count {
            let step = self.find_free().and_then(|cluster| {
                self.set_next(cluster, Next::End)?;
                if last == 0 {
                    first = cluster;
                } else {
                    self.set_next(last, Next::Cluster(cluster))?;
                }
                last = cluster;
                Ok(())
            });
            if step.is_err() {
                result = step;
                break;
            }
        }
        if let Err(error) = result {
            if first != 0 {
                self.release(first)?;
            }
            return Err(error);
        }
        self.free = self.free.map(|free| free.saturating_sub(count as u32));
        Ok(first)
    }

    fn find_free(&mut self) -> Result<u32, Error> {
        let count = self.shape.cluster_count;
        for _ in 0..count {
            let cluster = if self.shape.has(self.hint) {
                self.hint
            } else {
                2
            };
            self.hint = cluster + 1;
            if self.is_free(cluster)? {
                return Ok(cluster);
            }
        }
        Err(Error::Full)
    }

    /// Gives all clusters of a chain back.
    pub fn release(&mut self, first: u32) -> Result<(), Error> {
        let mut cluster = first;
        for _ in 0..self.shape.cluster_count {
            let next = self.next(cluster)?;
            if next != Next::Free {
                self.set_next(cluster, Next::Free)?;
                self.hint = self.hint.min(cluster);
                self.free = self.free.map(|free| free + 1);
            }
            match next {
                Next::Cluster(next) => cluster = next,
                _ => return Ok(()),
            }
        }
        Err(Error::Damaged)
    }

    /// How many clusters are free.
    pub fn count_free(&mut self) -> Result<u32, Error> {
        if let Some(free) = self.free {
            return Ok(free);
        }
        let mut free = 0;
        for cluster in 2..self.shape.cluster_count + 2 {
            free += u32::from(self.is_free(cluster)?);
        }
        self.free = Some(free);
        Ok(free)
    }
}

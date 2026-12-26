//! Changes to FAT. Someone can pull a stick out at any time, so new contents are
//! complete before a folder leads to them, and old ones only go after that. What
//! can happen is that some room is lost until Windows checks the stick, or that
//! something that was moving is in both places.

use super::folder::{DELETED, Item, write_time};
use super::names::{self, Short};
use super::shape::{Kind, Medium};
use super::volume::{Chain, Next, Volume};
use crate::abi::Error;
use crate::storage::unofs::Source;

const FOLDER: u8 = 1 << 4;
/// Backup programs look for files with this.
const IS_NEW: u8 = 1 << 5;
/// FAT has 32 bits for the size of a file.
const LARGEST_FILE: u64 = u32::MAX as u64;

impl<M: Medium> Volume<M> {
    /// Has to come before any change.
    fn start_change(&mut self) -> Result<(), Error> {
        if self.shape.is_read_only {
            return Err(Error::ReadOnly);
        }
        // Others would believe the old number of how much is free.
        self.with_info(|info| info[488..496].fill(0xFF))?;
        self.shape.info_sector = 0;
        Ok(())
    }

    /// Ends a change, and makes sure that nothing half done stays in memory.
    fn finish_change<T>(&mut self, result: Result<T, Error>) -> Result<T, Error> {
        let saved = self.save();
        if result.is_err() || saved.is_err() {
            self.forget();
        }
        saved.and(result)
    }

    /// Fills a part of a file that has room for it.
    fn fill(&mut self, chain: Chain, at: u64, length: u64, source: Source) -> Result<(), Error> {
        let mut buffer = [0; 4096];
        let mut done = 0;
        while done < length {
            // Going on at the start of a block means writing each of them once.
            let whole = 4096 - (at + done) % 4096;
            let part = &mut buffer[..whole.min(length - done) as usize];
            source(done, part)?;
            self.write_data(chain, at + done, part)?;
            done += part.len() as u64;
        }
        Ok(())
    }

    /// Writes into a file from an offset on, and makes it longer if it has to be.
    pub fn write(
        &mut self,
        folder: Chain,
        name: &str,
        offset: Option<u64>,
        length: u64,
        source: Source,
        now: u64,
    ) -> Result<(), Error> {
        self.start_change()?;
        let result = self.try_write(folder, name, offset, length, source, now);
        self.finish_change(result)
    }

    fn try_write(
        &mut self,
        folder: Chain,
        name: &str,
        offset: Option<u64>,
        length: u64,
        source: Source,
        now: u64,
    ) -> Result<(), Error> {
        let Some(item) = self.look_up(folder, name)? else {
            let start = offset.unwrap_or(0);
            let end = start.checked_add(length).ok_or(Error::Full)?;
            let first = self.new_contents(start, end, source)?;
            return self.add_or_undo(folder, name, first, end, now);
        };
        if item.is_folder {
            return Err(Error::IsAFolder);
        }
        let offset = offset.unwrap_or(item.size);
        let end = offset.checked_add(length).ok_or(Error::Full)?;
        let size = end.max(item.size);
        if size > LARGEST_FILE {
            return Err(Error::Full);
        }
        // The file may already have more clusters than it needs.
        let cluster_size = self.shape.cluster_size();
        let needed = size.div_ceil(cluster_size);
        let (mut have, mut last) = (0, 0);
        if item.chain.first != 0 {
            have = item.size.div_ceil(cluster_size).max(1);
            last = self
                .cluster_at(item.chain, have - 1)?
                .ok_or(Error::Damaged)?;
            while have < needed {
                match self.next(last)? {
                    Next::Cluster(next) => last = next,
                    Next::End => break,
                    Next::Free => return Err(Error::Damaged),
                }
                have += 1;
            }
        }
        let mut chain = item.chain;
        let mut added = 0;
        if have < needed {
            added = self.allocate(needed - have)?;
            if last == 0 {
                chain = Chain::from(added);
            } else {
                self.set_next(last, Next::Cluster(added))?;
            }
        }
        let gap = offset.saturating_sub(item.size);
        let mut zeros = |_: u64, buffer: &mut [u8]| {
            buffer.fill(0);
            Ok(())
        };
        let result = self
            .fill(chain, item.size, gap, &mut zeros)
            .and_then(|()| self.fill(chain, offset, length, source))
            .and_then(|()| self.save());
        if let Err(error) = result {
            if added != 0 {
                if last != 0 {
                    self.set_next(last, Next::End)?;
                }
                self.release(added)?;
            }
            return Err(error);
        }
        self.update_entry(folder, &item, chain.first, size, now)
    }

    /// Makes clusters for a file with zeros in front of what the source has.
    fn new_contents(&mut self, start: u64, end: u64, source: Source) -> Result<u32, Error> {
        if end > LARGEST_FILE {
            return Err(Error::Full);
        }
        if end == 0 {
            return Ok(0);
        }
        let first = self.allocate(end.div_ceil(self.shape.cluster_size()))?;
        let mut zeros = |_: u64, buffer: &mut [u8]| {
            buffer.fill(0);
            Ok(())
        };
        let chain = Chain::from(first);
        let result = self
            .fill(chain, 0, start, &mut zeros)
            .and_then(|()| self.fill(chain, start, end - start, source))
            .and_then(|()| self.save());
        if let Err(error) = result {
            self.release(first)?;
            return Err(error);
        }
        Ok(first)
    }

    fn add_or_undo(
        &mut self,
        folder: Chain,
        name: &str,
        first: u32,
        size: u64,
        now: u64,
    ) -> Result<(), Error> {
        let result = self.add_entry(folder, name, IS_NEW, first, size as u32, now);
        if result.is_err() && first != 0 {
            self.release(first)?;
        }
        result
    }

    fn update_entry(
        &mut self,
        folder: Chain,
        item: &Item,
        first: u32,
        size: u64,
        now: u64,
    ) -> Result<(), Error> {
        let mut entry = self.read_entry(folder, item.last)?.ok_or(Error::Damaged)?;
        set_contents(&mut entry, first, size as u32, now);
        entry[11] |= IS_NEW;
        self.write_entry(folder, item.last, &entry)
    }

    /// Gives a file new contents.
    pub fn replace(
        &mut self,
        folder: Chain,
        name: &str,
        length: u64,
        source: Source,
        now: u64,
    ) -> Result<(), Error> {
        self.start_change()?;
        let result = self.try_replace(folder, name, length, source, now);
        self.finish_change(result)
    }

    fn try_replace(
        &mut self,
        folder: Chain,
        name: &str,
        length: u64,
        source: Source,
        now: u64,
    ) -> Result<(), Error> {
        let item = self.look_up(folder, name)?;
        if item.is_some_and(|item| item.is_folder) {
            return Err(Error::IsAFolder);
        }
        let first = self.new_contents(0, length, source)?;
        let Some(item) = item else {
            return self.add_or_undo(folder, name, first, length, now);
        };
        self.update_entry(folder, &item, first, length, now)?;
        self.medium.flush()?;
        if item.chain.first != 0 {
            self.release(item.chain.first)?;
        }
        Ok(())
    }

    pub fn make_folder(&mut self, parent: Chain, name: &str, now: u64) -> Result<(), Error> {
        self.start_change()?;
        let result = self.try_make_folder(parent, name, now);
        self.finish_change(result)
    }

    fn try_make_folder(&mut self, parent: Chain, name: &str, now: u64) -> Result<(), Error> {
        if self.look_up(parent, name)?.is_some() {
            return Err(Error::AlreadyExists);
        }
        let first = self.allocate(1)?;
        let mut fill = || {
            self.clear_cluster(first)?;
            for (place, name, cluster) in [
                (0, *b".          ", first),
                (1, *b"..         ", self.parent_number(parent)),
            ] {
                let entry = new_entry(&name, FOLDER, cluster, 0, now);
                self.write_entry(Chain::from(first), place, &entry)?;
            }
            self.save()?;
            self.add_entry(parent, name, FOLDER, first, 0, now)
        };
        let result = fill();
        if result.is_err() {
            self.release(first)?;
        }
        result
    }

    /// How a folder calls the one that it is in. The top folder is always zero.
    fn parent_number(&self, parent: Chain) -> u32 {
        if parent.first == self.shape.top_cluster {
            0
        } else {
            parent.first
        }
    }

    /// Deletes a file or an empty folder.
    pub fn remove(&mut self, folder: Chain, item: &Item) -> Result<(), Error> {
        self.start_change()?;
        let result = self.try_remove(folder, item);
        self.finish_change(result)
    }

    fn try_remove(&mut self, folder: Chain, item: &Item) -> Result<(), Error> {
        if item.is_folder && self.next_item(item.chain, 0)?.is_some() {
            return Err(Error::NotEmpty);
        }
        self.remove_entries(folder, item)?;
        self.medium.flush()?;
        if item.chain.first != 0 {
            self.release(item.chain.first)?;
        }
        Ok(())
    }

    /// The short name goes first, because the others mean nothing without it.
    fn remove_entries(&mut self, folder: Chain, item: &Item) -> Result<(), Error> {
        for place in (item.first..=item.last).rev() {
            let mut entry = self.read_entry(folder, place)?.ok_or(Error::Damaged)?;
            entry[0] = DELETED;
            self.write_entry(folder, place, &entry)?;
        }
        Ok(())
    }

    /// Moves something into a folder, under a name that is free there.
    pub fn move_to(
        &mut self,
        from: Chain,
        item: &Item,
        to: Chain,
        name: &str,
    ) -> Result<(), Error> {
        self.start_change()?;
        let result = self.try_move(from, item, to, name);
        self.finish_change(result)
    }

    fn try_move(&mut self, from: Chain, item: &Item, to: Chain, name: &str) -> Result<(), Error> {
        let same = self.look_up(to, name)?;
        // Changing small letters into capital ones is fine.
        if same.is_some_and(|same| from != to || same.last != item.last) {
            return Err(Error::AlreadyExists);
        }
        let old = self.read_entry(from, item.last)?.ok_or(Error::Damaged)?;
        self.add_entry_like(to, name, &old)?;
        if item.is_folder && from != to {
            let mut entry = self.read_entry(item.chain, 1)?.ok_or(Error::Damaged)?;
            if entry[..2] == *b".." {
                set_cluster(&mut entry, self.parent_number(to));
                self.write_entry(item.chain, 1, &entry)?;
            }
        }
        self.medium.flush()?;
        self.remove_entries(from, item)
    }

    fn add_entry(
        &mut self,
        folder: Chain,
        name: &str,
        kind: u8,
        first: u32,
        size: u32,
        now: u64,
    ) -> Result<(), Error> {
        let entry = new_entry(b"           ", kind, first, size, now);
        self.add_entry_like(folder, name, &entry)
    }

    /// Adds an entry with a new name.
    fn add_entry_like(&mut self, folder: Chain, name: &str, entry: &[u8; 32]) -> Result<(), Error> {
        if !names::is_allowed(name) {
            return Err(Error::BadName);
        }
        let (basis, is_exact) = names::shorten(name);
        let short = self.free_short_name(folder, &basis, is_exact, name)?;
        let (long, count) = if is_exact && short == basis {
            ([[0; 32]; names::MOST_ENTRIES], 0)
        } else {
            names::long_entries(name, &short)
        };
        let start = self.free_places(folder, count as u64 + 1)?;
        for (place, long) in (start..).zip(&long[..count]) {
            self.write_entry(folder, place, long)?;
        }
        let mut entry = *entry;
        entry[..11].copy_from_slice(&short);
        // Nothing here is in small letters any more.
        entry[12] = 0;
        let last = start + count as u64;
        self.write_entry(folder, last, &entry)
    }

    fn free_short_name(
        &mut self,
        folder: Chain,
        basis: &Short,
        is_exact: bool,
        name: &str,
    ) -> Result<Short, Error> {
        if is_exact && !self.has_short_name(folder, basis)? {
            return Ok(*basis);
        }
        for number in 1..100 {
            // Many files can start in the same way. Trying all numbers would take
            // forever then, so the others get something from the whole name.
            let short = if number < 5 {
                names::with_number(basis, number)
            } else {
                names::with_check(basis, name, number)
            };
            if !self.has_short_name(folder, &short)? {
                return Ok(short);
            }
        }
        Err(Error::Full)
    }

    fn has_short_name(&mut self, folder: Chain, short: &Short) -> Result<bool, Error> {
        let mut place = 0;
        while let Some(entry) = self
            .read_entry(folder, place)?
            .filter(|entry| entry[0] != 0)
        {
            if entry[..11] == *short && entry[11] & 0x3F != super::folder::LONG_NAME {
                return Ok(true);
            }
            place += 1;
        }
        Ok(false)
    }

    /// Finds free places next to each other. The folder grows if it has none.
    fn free_places(&mut self, folder: Chain, count: u64) -> Result<u64, Error> {
        /// The specification does not allow more.
        const MOST: u64 = 65_536;
        // Behind the end, there can be anything.
        let (mut start, mut is_end) = (0, false);
        for place in 0..MOST {
            let entry = match self.read_entry(folder, place)? {
                Some(entry) => entry,
                None => {
                    self.grow_folder(folder, place)?;
                    self.read_entry(folder, place)?.ok_or(Error::Damaged)?
                }
            };
            is_end |= entry[0] == 0;
            if !is_end && entry[0] != DELETED {
                start = place + 1;
            } else if place + 1 - start == count {
                // The zero that marks the end moves on, if this used it up.
                if is_end
                    && let Some(mut next) = self.read_entry(folder, place + 1)?
                    && next[0] != 0
                {
                    next[0] = 0;
                    self.write_entry(folder, place + 1, &next)?;
                }
                return Ok(start);
            }
        }
        Err(Error::Full)
    }

    fn grow_folder(&mut self, folder: Chain, places: u64) -> Result<(), Error> {
        if folder.first == 0 || self.shape.kind == Kind::ExFat {
            return Err(Error::Full);
        }
        let clusters = places * 32 / self.shape.cluster_size();
        let last = self.cluster_at(folder, clusters.saturating_sub(1))?;
        let last = last.ok_or(Error::Damaged)?;
        let new = self.allocate(1)?;
        self.clear_cluster(new)?;
        self.set_next(last, Next::Cluster(new))?;
        self.save_table()
    }
}

fn set_cluster(entry: &mut [u8; 32], cluster: u32) {
    entry[26..28].copy_from_slice(&(cluster as u16).to_le_bytes());
    entry[20..22].copy_from_slice(&((cluster >> 16) as u16).to_le_bytes());
}

fn set_contents(entry: &mut [u8; 32], first: u32, size: u32, now: u64) {
    let (date, time) = write_time(now);
    set_cluster(entry, first);
    entry[28..32].copy_from_slice(&size.to_le_bytes());
    entry[22..24].copy_from_slice(&time.to_le_bytes());
    // When it was changed, and when it was read.
    entry[24..26].copy_from_slice(&date.to_le_bytes());
    entry[18..20].copy_from_slice(&date.to_le_bytes());
}

fn new_entry(name: &Short, kind: u8, first: u32, size: u32, now: u64) -> [u8; 32] {
    let mut entry = [0; 32];
    entry[..11].copy_from_slice(name);
    entry[11] = kind;
    set_contents(&mut entry, first, size, now);
    let (date, time) = write_time(now);
    entry[14..16].copy_from_slice(&time.to_le_bytes());
    entry[16..18].copy_from_slice(&date.to_le_bytes());
    entry
}

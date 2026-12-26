//! Reads and writes what is in files, and finds free blocks for it.

use super::{Source, Volume, Way};
use crate::abi::{BLOCK_SIZE, Error};
use crate::storage::unofs::layout::{Entry, HEADERS, MAX_LEVELS, POINTERS, Pointer, capacity};
use crate::util::checksum::checksum;
use core::ops::Range;

impl Volume {
    pub(super) fn find_used_blocks(&mut self) -> Result<(), Error> {
        let top = self.top;
        self.mark_contents(top.contents, top.levels)?;
        self.for_all_in(&top, &mut |volume, entry, _| {
            volume.mark_contents(entry.contents, entry.levels)
        })
    }

    pub(super) fn mark_contents(&mut self, pointer: Pointer, level: u8) -> Result<(), Error> {
        if pointer.is_none() {
            return Ok(());
        }
        self.blocks.mark(pointer.block)?;
        if level > 0 {
            for place in 0..POINTERS {
                self.load(pointer, level)?;
                let next = Pointer::from_table(&self.buffers[usize::from(level)], place);
                self.mark_contents(next, level - 1)?;
            }
        }
        Ok(())
    }

    /// Goes through everything in a folder, and in the folders in there. Also
    /// says how deep each entry is.
    pub(super) fn for_all_in(
        &mut self,
        start: &Entry,
        action: &mut dyn FnMut(&mut Self, &Entry, usize) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let mut way = Way::new(*start);
        // Where to go on in the folder at the end of the way.
        let mut next = 0;
        loop {
            let folder = way.entry;
            if let Some((place, entry)) = self.next_entry(&folder, next)? {
                action(self, &entry, way.length + 1)?;
                next = place + 1;
                if entry.is_folder() {
                    way.push(place, entry).map_err(|_| Error::Damaged)?;
                    next = 0;
                }
            } else if let Some(length) = way.length.checked_sub(1) {
                next = way.places[length] + 1;
                way.length = length;
                way.entry = self.follow(start, way.places())?;
            } else {
                return Ok(());
            }
        }
    }

    /// What is at the end of a way that starts at a folder.
    pub(super) fn follow(&mut self, folder: &Entry, places: &[u64]) -> Result<Entry, Error> {
        let mut entry = *folder;
        for &place in places {
            let next = self.next_entry(&entry, place)?;
            entry = next.ok_or(Error::Damaged)?.1;
        }
        Ok(entry)
    }

    // Reading and writing blocks.

    pub(super) fn load(&mut self, pointer: Pointer, level: u8) -> Result<(), Error> {
        let level = usize::from(level);
        if self.loaded[level] == pointer.block {
            return Ok(());
        }
        if !self.blocks.is_valid(pointer.block) {
            return Err(Error::Damaged);
        }
        self.loaded[level] = 0;
        let storage = self.storage()?;
        storage.read(pointer.block.into(), &mut self.buffers[level])?;
        if checksum(&self.buffers[level]) != pointer.checksum {
            return Err(Error::Damaged);
        }
        self.loaded[level] = pointer.block;
        Ok(())
    }

    /// Loads a block to change it.
    pub(super) fn load_to_change(&mut self, pointer: Pointer, level: u8) -> Result<(), Error> {
        if pointer.is_none() {
            self.buffers[usize::from(level)].fill(0);
        } else {
            self.load(pointer, level)?;
        }
        self.loaded[usize::from(level)] = 0;
        Ok(())
    }

    /// Writes a buffer to a new block, instead of the one that it came from.
    pub(super) fn save(
        &mut self,
        old: Pointer,
        level: u8,
        is_urgent: bool,
    ) -> Result<Pointer, Error> {
        let block = self.blocks.take(is_urgent)?;
        if !old.is_none() {
            self.blocks.give_back(old.block);
        }
        self.count_write()?;
        let buffer = &self.buffers[usize::from(level)];
        self.storage()?.write(block.into(), buffer)?;
        for loaded in &mut self.loaded {
            if *loaded == block {
                *loaded = 0;
            }
        }
        self.loaded[usize::from(level)] = block;
        Ok(Pointer {
            block,
            checksum: checksum(buffer),
        })
    }

    pub(super) fn count_write(&mut self) -> Result<(), Error> {
        if let Some(left) = &mut self.writes_left {
            *left = left.checked_sub(1).ok_or(Error::DeviceFailed)?;
        }
        Ok(())
    }

    /// Makes a change count, or takes it back if it did not work.
    pub(super) fn finish<T>(&mut self, result: Result<T, Error>) -> Result<T, Error> {
        let result = result.and_then(|value| {
            // The header must not be there before everything else is.
            self.storage()?.flush()?;
            Ok(value)
        });
        if result.is_err() {
            self.top = self.saved_top;
            self.blocks.undo_changes();
            self.loaded = [0; _];
            return result;
        }
        self.number += 1;
        let place = self.number % u64::from(HEADERS);
        let block = self.header().to_block();
        let storage = self.storage()?;
        let saved = self
            .count_write()
            .and_then(|()| storage.write(place, &block))
            .and_then(|()| storage.flush());
        if saved.is_err() {
            // Nobody knows which state the disk has now, so look again.
            self.forget();
            return Err(Error::DeviceFailed);
        }
        self.saved_top = self.top;
        self.blocks.keep_changes();
        result
    }

    // The contents of files and folders.

    /// Finds one of a file's blocks, and loads it to the buffer at the bottom.
    /// Returns false if it is all zeros.
    pub(super) fn load_contents(&mut self, entry: &Entry, block: u64) -> Result<bool, Error> {
        let mut pointer = entry.contents;
        for level in (1..=entry.levels).rev() {
            if pointer.is_none() {
                return Ok(false);
            }
            self.load(pointer, level)?;
            let place = block / POINTERS.pow(u32::from(level) - 1) % POINTERS;
            pointer = Pointer::from_table(&self.buffers[usize::from(level)], place);
        }
        if pointer.is_none() {
            return Ok(false);
        }
        self.load(pointer, 0)?;
        Ok(true)
    }

    /// Reads up to a block, and returns how much there was.
    pub(super) fn read_contents(
        &mut self,
        entry: &Entry,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, Error> {
        let left = entry.size.saturating_sub(offset);
        let start = (offset % BLOCK_SIZE as u64) as usize;
        let count = buffer.len().min(BLOCK_SIZE - start);
        let count = left.min(count as u64) as usize;
        let buffer = &mut buffer[..count];
        if count == 0 {
        } else if self.load_contents(entry, offset / BLOCK_SIZE as u64)? {
            buffer.copy_from_slice(&self.buffers[0][start..start + count]);
        } else {
            buffer.fill(0);
        }
        Ok(count)
    }

    /// Changes a part of a file or folder, which can get longer.
    pub(super) fn write_contents(
        &mut self,
        entry: &mut Entry,
        range: Range<u64>,
        is_urgent: bool,
        source: Source,
    ) -> Result<(), Error> {
        if range.end > capacity(MAX_LEVELS) {
            return Err(Error::Full);
        }
        if range.is_empty() {
            return Ok(());
        }
        while capacity(entry.levels) < range.end {
            entry.levels += 1;
            if !entry.contents.is_none() {
                self.load_to_change(Pointer::NONE, entry.levels)?;
                let buffer = &mut self.buffers[usize::from(entry.levels)];
                entry.contents.put_in_table(buffer, 0);
                entry.contents = self.save(Pointer::NONE, entry.levels, is_urgent)?;
            }
        }
        let (old, levels) = (entry.contents, entry.levels);
        entry.contents = self.write_part(old, levels, 0, &range, is_urgent, source)?;
        entry.size = entry.size.max(range.end);
        Ok(())
    }

    /// Writes the part of the range that is behind a pointer, which leads to the
    /// contents from `start` on. Returns the new pointer.
    pub(super) fn write_part(
        &mut self,
        old: Pointer,
        level: u8,
        start: u64,
        range: &Range<u64>,
        is_urgent: bool,
        source: Source,
    ) -> Result<Pointer, Error> {
        let from = range.start.max(start) - start;
        let to = range.end.min(start + capacity(level)) - start;
        if level == 0 {
            let is_whole = to - from == BLOCK_SIZE as u64;
            self.load_to_change(if is_whole { Pointer::NONE } else { old }, 0)?;
            let part = &mut self.buffers[0][from as usize..to as usize];
            source(start + from - range.start, part)?;
        } else {
            self.load_to_change(old, level)?;
            let step = capacity(level - 1);
            for place in from / step..to.div_ceil(step) {
                let next = Pointer::from_table(&self.buffers[usize::from(level)], place);
                let start = start + place * step;
                let next = self.write_part(next, level - 1, start, range, is_urgent, source)?;
                next.put_in_table(&mut self.buffers[usize::from(level)], place);
            }
        }
        self.save(old, level, is_urgent)
    }

    pub(super) fn free_contents(&mut self, pointer: Pointer, level: u8) -> Result<(), Error> {
        if pointer.is_none() {
            return Ok(());
        }
        if level > 0 {
            for place in 0..POINTERS {
                self.load(pointer, level)?;
                let next = Pointer::from_table(&self.buffers[usize::from(level)], place);
                self.free_contents(next, level - 1)?;
            }
        }
        self.blocks.give_back(pointer.block);
        Ok(())
    }
}

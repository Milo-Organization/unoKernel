//! Remembers which blocks are in use.

use super::layout::HEADERS;
use crate::abi::Error;

/// unoFS can use this many blocks, which are 4 GiB. The rest of a bigger
/// partition stays free.
pub const MAX_BLOCKS: u32 = 1 << 20;

/// Blocks that only get used for deleting things, and for changes to folders.
/// Without them, there would be no way out of a full disk.
const RESERVE: u32 = 48;

struct Set([u64; MAX_BLOCKS as usize / 64]);

impl Set {
    const EMPTY: Self = Self([0; _]);

    fn contains(&self, block: u32) -> bool {
        self.0[block as usize / 64] >> (block % 64) & 1 != 0
    }

    fn set(&mut self, block: u32, value: bool) {
        let word = &mut self.0[block as usize / 64];
        *word = *word & !(1 << (block % 64)) | u64::from(value) << (block % 64);
    }
}

pub struct Blocks {
    count: u32,
    in_use: Set,
    used: u32,
    /// Taken since the last time that everything was saved.
    new: Set,
    /// Not needed any more once everything is saved. Until then, the old state
    /// has to stay as it is.
    old: Set,
    /// Where to look for the next free one.
    next: u32,
}

impl Blocks {
    pub const NONE: Self = Self {
        count: 0,
        in_use: Set::EMPTY,
        used: 0,
        new: Set::EMPTY,
        old: Set::EMPTY,
        next: 0,
    };

    /// Forgets everything. Only the headers are in use after this.
    pub fn reset(&mut self, count: u32) {
        self.count = count.min(MAX_BLOCKS);
        self.in_use.0.fill(0);
        self.new.0.fill(0);
        self.old.0.fill(0);
        for block in 0..HEADERS {
            self.in_use.set(block, true);
        }
        self.used = HEADERS;
        self.next = HEADERS;
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    /// How many can still be used for files.
    pub fn free(&self) -> u32 {
        (self.count - self.used).saturating_sub(RESERVE)
    }

    pub fn is_valid(&self, block: u32) -> bool {
        (HEADERS..self.count).contains(&block)
    }

    /// Notes that a block is in use. Fails if it is already, because everything
    /// has blocks of its own.
    pub fn mark(&mut self, block: u32) -> Result<(), Error> {
        if !self.is_valid(block) || self.in_use.contains(block) {
            return Err(Error::Damaged);
        }
        self.in_use.set(block, true);
        self.used += 1;
        Ok(())
    }

    pub fn take(&mut self, may_use_reserve: bool) -> Result<u32, Error> {
        if self.used >= self.count || (!may_use_reserve && self.free() == 0) {
            return Err(Error::Full);
        }
        let places = (self.next..self.count).chain(HEADERS..self.next);
        let block = { places }
            .find(|&block| !self.in_use.contains(block))
            .ok_or(Error::Full)?;
        self.in_use.set(block, true);
        self.new.set(block, true);
        self.used += 1;
        self.next = if block + 1 < self.count {
            block + 1
        } else {
            HEADERS
        };
        Ok(block)
    }

    pub fn give_back(&mut self, block: u32) {
        if self.new.contains(block) {
            // The saved state knows nothing about this one.
            self.new.set(block, false);
            self.in_use.set(block, false);
            self.used -= 1;
        } else {
            self.old.set(block, true);
        }
    }

    /// Everything is saved, so the old blocks are free now.
    pub fn keep_changes(&mut self) {
        for i in 0..self.words() {
            self.in_use.0[i] &= !self.old.0[i];
            self.used -= self.old.0[i].count_ones();
            (self.new.0[i], self.old.0[i]) = (0, 0);
        }
    }

    /// Goes back to what was saved.
    pub fn undo_changes(&mut self) {
        for i in 0..self.words() {
            self.in_use.0[i] &= !self.new.0[i];
            self.used -= self.new.0[i].count_ones();
            (self.new.0[i], self.old.0[i]) = (0, 0);
        }
    }

    fn words(&self) -> usize {
        (self.count as usize).div_ceil(64)
    }
}

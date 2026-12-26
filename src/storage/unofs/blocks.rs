//! Remembers which blocks are in use.

use super::layout::HEADERS;
use crate::FRAMES;
use crate::abi::Error;
use crate::memory::frames::{FRAME_SIZE, Frame};
use crate::util::sync::SpinLock;

/// unoFS can use this many blocks, which are 2 TiB. The rest of a bigger
/// partition stays free.
pub const MAX_BLOCKS: u32 = 1 << 29;

/// Blocks that only get used for deleting things, and for changes to folders.
/// Without them, there would be no way out of a full disk.
const RESERVE: u32 = 48;

/// How many words are in a page, and how many blocks those are for.
const WORDS: usize = FRAME_SIZE as usize / 8;
const PER_PAGE: u32 = WORDS as u32 * 64;

type Words = [u64; WORDS];

/// A bit for every block. Pages only exist where there are ones, so that a big
/// disk does not need much memory.
struct Set([Option<Page>; (MAX_BLOCKS / PER_PAGE) as usize]);

struct Page(Frame);

impl Page {
    fn new() -> Option<Self> {
        let mut page = Self(FRAMES.lock().allocate()?);
        page.words_mut().fill(0);
        Some(page)
    }

    fn words(&self) -> &Words {
        // SAFETY: the page is ours, and identity mapped. It gets filled with
        // zeros before anyone reads it.
        unsafe { &*(self.0.address() as *const Words) }
    }

    fn words_mut(&mut self) -> &mut Words {
        // SAFETY: as above, and any numbers are fine.
        unsafe { &mut *(self.0.address() as *mut Words) }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        // SAFETY: this is the only owner, and it is going away.
        let frame = unsafe { Frame::from_address(self.0.address()) };
        FRAMES.lock().free(frame);
    }
}

fn place(block: u32) -> (usize, usize, u64) {
    let word = (block % PER_PAGE / 64) as usize;
    ((block / PER_PAGE) as usize, word, 1 << (block % 64))
}

impl Set {
    const EMPTY: Self = Self([const { None }; _]);

    fn clear(&mut self) {
        self.0.fill_with(|| None);
    }

    fn contains(&self, block: u32) -> bool {
        let (page, word, bit) = place(block);
        let page = self.0[page].as_ref();
        page.is_some_and(|page| page.words()[word] & bit != 0)
    }

    fn add(&mut self, block: u32) -> Result<(), Error> {
        let (page, word, bit) = place(block);
        let page = &mut self.0[page];
        if page.is_none() {
            *page = Some(Page::new().ok_or(Error::OutOfMemory)?);
        }
        if let Some(page) = page {
            page.words_mut()[word] |= bit;
        }
        Ok(())
    }

    fn remove(&mut self, block: u32) {
        let (page, word, bit) = place(block);
        if let Some(page) = &mut self.0[page] {
            page.words_mut()[word] &= !bit;
        }
    }

    /// Finds a block that is not in here.
    fn find_missing(&self, blocks: core::ops::Range<u32>) -> Option<u32> {
        let mut block = blocks.start;
        while block < blocks.end {
            let (page, word, bit) = place(block);
            let Some(page) = &self.0[page] else {
                return Some(block);
            };
            let word = page.words()[word];
            if word & bit == 0 {
                return Some(block);
            }
            // Skip a whole word if it is full.
            block += if word == u64::MAX { 64 - block % 64 } else { 1 };
        }
        None
    }

    /// Takes everything out that is in `other`, and empties that. Returns how
    /// many blocks those were.
    fn subtract(&mut self, other: &mut Self) -> u32 {
        let mut count = 0;
        for (mine, other) in self.0.iter_mut().zip(&mut other.0) {
            let (Some(mine), Some(other)) = (mine, other.take()) else {
                continue;
            };
            for (mine, other) in mine.words_mut().iter_mut().zip(other.words()) {
                *mine &= !other;
                count += other.count_ones();
            }
        }
        count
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
        self.in_use.clear();
        self.new.clear();
        self.old.clear();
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
        self.in_use.add(block)?;
        self.used += 1;
        Ok(())
    }

    pub fn take(&mut self, may_use_reserve: bool) -> Result<u32, Error> {
        if self.used >= self.count || (!may_use_reserve && self.free() == 0) {
            return Err(Error::Full);
        }
        let block = self
            .in_use
            .find_missing(self.next..self.count)
            .or_else(|| self.in_use.find_missing(HEADERS..self.next))
            .ok_or(Error::Full)?;
        self.new.add(block)?;
        self.in_use.add(block).inspect_err(|_| {
            self.new.remove(block);
        })?;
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
            self.new.remove(block);
            self.in_use.remove(block);
            self.used -= 1;
        } else {
            // Without memory for this, the block only becomes free when the disk
            // gets opened the next time.
            let _ = self.old.add(block);
        }
    }

    /// Everything is saved, so the old blocks are free now.
    pub fn keep_changes(&mut self) {
        self.used -= self.in_use.subtract(&mut self.old);
        self.new.clear();
    }

    /// Goes back to what was saved.
    pub fn undo_changes(&mut self) {
        self.used -= self.in_use.subtract(&mut self.new);
        self.old.clear();
    }
}

pub fn self_test() {
    // This is too big for a stack.
    static BLOCKS: SpinLock<Blocks> = SpinLock::new(Blocks::NONE);

    let mut blocks = BLOCKS.lock();
    // Two pages of blocks, where the first one gets full.
    let count = PER_PAGE + 100;
    blocks.reset(count);
    let free = blocks.free();
    for block in HEADERS..PER_PAGE {
        assert_eq!(blocks.take(false), Ok(block));
    }
    assert_eq!(blocks.take(false), Ok(PER_PAGE));
    assert_eq!(blocks.mark(PER_PAGE), Err(Error::Damaged));
    assert_eq!(blocks.mark(count), Err(Error::Damaged));
    blocks.keep_changes();
    assert_eq!(free - blocks.free(), PER_PAGE - 1);

    // Saved ones have to stay for as long as going back is possible.
    blocks.give_back(70);
    blocks.give_back(PER_PAGE);
    for _ in 0..blocks.free() {
        let block = blocks.take(false).expect("there is room");
        assert!(block != 70 && block != PER_PAGE);
    }
    assert_eq!(blocks.take(false), Err(Error::Full));
    blocks.undo_changes();
    assert_eq!(free - blocks.free(), PER_PAGE - 1);
    blocks.give_back(70);
    blocks.keep_changes();
    assert_eq!(free - blocks.free(), PER_PAGE - 2);
    blocks.next = HEADERS;
    assert_eq!(blocks.take(false), Ok(70));
    blocks.reset(0);
}

//! The files and folders on a partition.
//!
//! Nothing that is saved ever gets changed in place. A change goes to free
//! blocks, and so do all blocks that lead there. Writing a new header then makes
//! all of it count at once. If the power fails before that, the old header still
//! leads to the old state, which is all there.

mod actions;
mod contents;
mod entries;

use super::blocks::{Blocks, MAX_BLOCKS};
use super::layout::{Block, Entry, HEADERS, Header, Kind, MAX_LEVELS};
use super::path::MAX_DEPTH;
use crate::abi::{BLOCK_SIZE, Error};
use crate::clock;
use crate::drivers::disk::{self, Storage};
use crate::users::User;

/// Fills a buffer with what comes at an offset of the new contents.
pub type Source<'a> = &'a mut dyn FnMut(u64, &mut [u8]) -> Result<(), Error>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// There is no partition.
    Missing,
    /// The partition has something else on it.
    Unknown,
    Ready,
    /// A folder cannot be read. Nothing knows what else is in use, so nothing
    /// may be written.
    ReadOnly,
}

/// Something that was found, and the way there from the top. It says in which
/// place of each folder to go on.
#[derive(Clone, Copy)]
struct Way {
    places: [u64; MAX_DEPTH],
    length: usize,
    /// What is at the end.
    entry: Entry,
}

impl Way {
    /// Starts at a folder.
    fn new(folder: Entry) -> Self {
        Self {
            places: [0; _],
            length: 0,
            entry: folder,
        }
    }

    fn push(&mut self, place: u64, entry: Entry) -> Result<(), Error> {
        *self.places.get_mut(self.length).ok_or(Error::BadName)? = place;
        self.length += 1;
        self.entry = entry;
        Ok(())
    }

    fn places(&self) -> &[u64] {
        &self.places[..self.length]
    }

    /// Does this lead to something in there, or to that itself?
    fn is_inside(&self, other: &Self) -> bool {
        self.places().starts_with(other.places())
    }
}

const LEVELS: usize = MAX_LEVELS as usize + 1;

pub struct Volume {
    /// Who uses it right now.
    pub user: User,
    storage: Option<Storage>,
    state: State,
    blocks: Blocks,
    /// The number of the newest header.
    number: u64,
    /// The top folder, including changes that are not saved yet.
    top: Entry,
    saved_top: Entry,
    /// A block for each level, with contents at the bottom and pointers above.
    buffers: [Block; LEVELS],
    /// What is in each of the buffers, or zero.
    loaded: [u32; LEVELS],
    /// Only for tests: the power fails after writing this many blocks.
    pub writes_left: Option<u32>,
}

impl Volume {
    pub const NONE: Self = Self {
        user: User::ROOT,
        storage: None,
        state: State::Missing,
        blocks: Blocks::NONE,
        number: 0,
        top: Entry::new(Kind::Folder),
        saved_top: Entry::new(Kind::Folder),
        buffers: [[0; BLOCK_SIZE]; LEVELS],
        loaded: [0; LEVELS],
        writes_left: None,
    };

    /// Notices when the partition is another one, or gone.
    pub fn update(&mut self) {
        let storage = disk::storage();
        if self.storage != storage {
            self.open(storage);
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Forgets everything, so that it gets read from the disk again.
    pub fn forget(&mut self) {
        self.storage = None;
        self.state = State::Missing;
    }

    pub fn check_readable(&self) -> Result<(), Error> {
        match self.state {
            State::Missing => Err(Error::NoStorage),
            State::Unknown => Err(Error::NotFormatted),
            State::Ready | State::ReadOnly => Ok(()),
        }
    }

    fn check_writable(&self) -> Result<(), Error> {
        self.check_readable()?;
        if self.state == State::ReadOnly {
            return Err(Error::Damaged);
        }
        Ok(())
    }

    fn storage(&self) -> Result<Storage, Error> {
        self.storage.ok_or(Error::NoStorage)
    }

    // Finding out what is there.

    fn open(&mut self, storage: Option<Storage>) {
        self.storage = storage;
        self.state = State::Missing;
        self.loaded = [0; _];
        if let Some(storage) = storage {
            self.state = match self.read_headers(&storage) {
                Ok(true) => match self.find_used_blocks() {
                    Ok(()) => State::Ready,
                    Err(_) => State::ReadOnly,
                },
                Ok(false) => match self.format_if_empty(&storage) {
                    Ok(true) => State::Ready,
                    _ => State::Unknown,
                },
                Err(_) => State::Unknown,
            };
        }
    }

    /// Finds the newest header that is not damaged.
    fn read_headers(&mut self, storage: &Storage) -> Result<bool, Error> {
        let mut newest: Option<Header> = None;
        for block in 0..u64::from(HEADERS).min(storage.blocks()) {
            storage.read(block, &mut self.buffers[0])?;
            let header = Header::from_block(&self.buffers[0]);
            let header = header.filter(|h| u64::from(h.blocks) <= storage.blocks());
            if header.is_some_and(|h| newest.is_none_or(|newest| h.number > newest.number)) {
                newest = header;
            }
        }
        let Some(header) = newest else {
            return Ok(false);
        };
        self.number = header.number;
        self.top = header.top;
        self.saved_top = header.top;
        // An older kernel could not use all of a big partition.
        self.blocks.reset(usable_blocks(storage));
        Ok(true)
    }

    /// New partitions are empty. Anything else could be important to someone.
    fn format_if_empty(&mut self, storage: &Storage) -> Result<bool, Error> {
        const LOOK_AT: u64 = 16;

        let blocks = storage.blocks();
        let first = 0..blocks.min(LOOK_AT);
        for block in first.chain(blocks.saturating_sub(1)..blocks) {
            storage.read(block, &mut self.buffers[0])?;
            if self.buffers[0].iter().any(|&byte| byte != 0) {
                return Ok(false);
            }
        }
        self.write_empty(storage)?;
        Ok(true)
    }

    /// Makes it empty, no matter what is on it.
    pub fn format(&mut self) -> Result<(), Error> {
        let storage = self.storage()?;
        self.write_empty(&storage)?;
        self.state = State::Ready;
        Ok(())
    }

    fn write_empty(&mut self, storage: &Storage) -> Result<(), Error> {
        const SMALLEST: u64 = 64;

        if storage.blocks() < SMALLEST {
            return Err(Error::Full);
        }
        self.loaded = [0; _];
        self.blocks.reset(usable_blocks(storage));
        self.top = Entry::new(Kind::Folder);
        self.saved_top = self.top;
        self.number = 1;
        // The old headers must not count any more, whatever their numbers are.
        storage.write(0, &[0; BLOCK_SIZE])?;
        storage.flush()?;
        storage.write(1, &self.header().to_block())?;
        storage.flush()
    }

    fn header(&self) -> Header {
        Header {
            number: self.number,
            blocks: self.blocks.count(),
            top: self.top,
        }
    }

    /// Only for tests.
    pub fn newest_header(&self) -> u32 {
        (self.number % u64::from(HEADERS)) as u32
    }
}

fn usable_blocks(storage: &Storage) -> u32 {
    storage.blocks().min(MAX_BLOCKS.into()) as u32
}

fn now() -> u64 {
    clock::seconds().unwrap_or(0)
}

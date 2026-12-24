//! The files and folders on a partition.
//!
//! Nothing that is saved ever gets changed in place. A change goes to free
//! blocks, and so do all blocks that lead there. Writing a new header then makes
//! all of it count at once. If the power fails before that, the old header still
//! leads to the old state, which is all there.

use super::blocks::{Blocks, MAX_BLOCKS};
use super::layout::{
    Block, ENTRIES, Entry, HEADERS, Header, Kind, MAX_LEVELS, POINTERS, Pointer, capacity,
};
use super::path::{MAX_DEPTH, Path, is_same_name};
use crate::abi::{BLOCK_SIZE, Error, rights};
use crate::clock;
use crate::drivers::disk::{self, Storage};
use crate::users::User;
use crate::util::checksum::checksum;
use core::ops::Range;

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

    fn find_used_blocks(&mut self) -> Result<(), Error> {
        let top = self.top;
        self.mark_contents(top.contents, top.levels)?;
        self.for_all_in(&top, &mut |volume, entry, _| {
            volume.mark_contents(entry.contents, entry.levels)
        })
    }

    fn mark_contents(&mut self, pointer: Pointer, level: u8) -> Result<(), Error> {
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
    fn for_all_in(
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
    fn follow(&mut self, folder: &Entry, places: &[u64]) -> Result<Entry, Error> {
        let mut entry = *folder;
        for &place in places {
            let next = self.next_entry(&entry, place)?;
            entry = next.ok_or(Error::Damaged)?.1;
        }
        Ok(entry)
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

    // Reading and writing blocks.

    fn load(&mut self, pointer: Pointer, level: u8) -> Result<(), Error> {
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
    fn load_to_change(&mut self, pointer: Pointer, level: u8) -> Result<(), Error> {
        if pointer.is_none() {
            self.buffers[usize::from(level)].fill(0);
        } else {
            self.load(pointer, level)?;
        }
        self.loaded[usize::from(level)] = 0;
        Ok(())
    }

    /// Writes a buffer to a new block, instead of the one that it came from.
    fn save(&mut self, old: Pointer, level: u8, is_urgent: bool) -> Result<Pointer, Error> {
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

    fn count_write(&mut self) -> Result<(), Error> {
        if let Some(left) = &mut self.writes_left {
            *left = left.checked_sub(1).ok_or(Error::DeviceFailed)?;
        }
        Ok(())
    }

    /// Makes a change count, or takes it back if it did not work.
    fn finish<T>(&mut self, result: Result<T, Error>) -> Result<T, Error> {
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
    fn load_contents(&mut self, entry: &Entry, block: u64) -> Result<bool, Error> {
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
    fn read_contents(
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
    fn write_contents(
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
    fn write_part(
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

    fn free_contents(&mut self, pointer: Pointer, level: u8) -> Result<(), Error> {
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

    // Folders.

    /// The first entry at a place or after it, and its own place.
    fn next_entry(&mut self, folder: &Entry, place: u64) -> Result<Option<(u64, Entry)>, Error> {
        for place in place..folder.size / Entry::SIZE as u64 {
            if self.load_contents(folder, place / ENTRIES)? {
                let start = (place % ENTRIES) as usize * Entry::SIZE;
                let data = &self.buffers[0][start..start + Entry::SIZE];
                let entry = Entry::from_bytes(data, false).map_err(|()| Error::Damaged)?;
                if let Some(entry) = entry {
                    return Ok(Some((place, entry)));
                }
            }
        }
        Ok(None)
    }

    fn find_entry(&mut self, folder: &Entry, name: &str) -> Result<Option<(u64, Entry)>, Error> {
        let mut place = 0;
        while let Some((found, entry)) = self.next_entry(folder, place)? {
            if is_same_name(entry.name(), name) {
                return Ok(Some((found, entry)));
            }
            place = found + 1;
        }
        Ok(None)
    }

    fn check_seen(&self, entry: &Entry) -> Result<(), Error> {
        let may = entry.can_be_seen_by(self.user);
        may.then_some(()).ok_or(Error::NotAllowed)
    }

    fn check_changed(&self, entry: &Entry) -> Result<(), Error> {
        let may = entry.can_be_changed_by(self.user);
        may.then_some(()).ok_or(Error::NotAllowed)
    }

    /// Finds something, as long as the user may look into all folders on the way.
    fn find(&mut self, path: &Path) -> Result<Way, Error> {
        let mut way = Way::new(self.top);
        for name in path.names() {
            let folder = way.entry;
            if !folder.is_folder() {
                return Err(Error::NotAFolder);
            }
            self.check_seen(&folder)?;
            let (place, entry) = self.find_entry(&folder, name)?.ok_or(Error::NotFound)?;
            way.push(place, entry)?;
        }
        Ok(way)
    }

    fn find_folder(&mut self, path: &Path) -> Result<Way, Error> {
        let way = self.find(path)?;
        if !way.entry.is_folder() {
            return Err(Error::NotAFolder);
        }
        Ok(way)
    }

    /// Puts an entry that changed into its folder, and that one into its own,
    /// all the way to the top.
    fn put_back(&mut self, way: &Way, is_new: bool) -> Result<(), Error> {
        let mut entry = way.entry;
        let mut places = way.places();
        while let Some((&place, before)) = places.split_last() {
            let top = self.top;
            let mut folder = self.follow(&top, before)?;
            self.write_entry(&mut folder, place, &entry.to_bytes())?;
            if is_new && places.len() == way.length {
                folder.changed = now();
            }
            (entry, places) = (folder, before);
        }
        self.top = entry;
        Ok(())
    }

    fn write_entry(
        &mut self,
        folder: &mut Entry,
        place: u64,
        data: &[u8; Entry::SIZE],
    ) -> Result<(), Error> {
        let start = place * Entry::SIZE as u64;
        let range = start..start + Entry::SIZE as u64;
        self.write_contents(folder, range, true, &mut |offset, buffer| {
            buffer.copy_from_slice(&data[offset as usize..][..buffer.len()]);
            Ok(())
        })
    }

    /// Adds an entry to the folder at the end of the way, and goes there. It is
    /// only there after `put_back`.
    fn add_entry(&mut self, way: &mut Way, entry: Entry) -> Result<(), Error> {
        // Even an empty file needs a place in its folder.
        if self.blocks.free() == 0 {
            return Err(Error::Full);
        }
        let folder = way.entry;
        // Places get free when something is deleted.
        let mut free = 0;
        while let Some((place, _)) = self.next_entry(&folder, free)? {
            if place != free {
                break;
            }
            free += 1;
        }
        way.push(free, entry)
    }

    /// Frees the place of what is at the end of the way.
    fn remove_entry(&mut self, way: &Way) -> Result<(), Error> {
        let (&place, before) = way.places().split_last().ok_or(Error::BadName)?;
        let top = self.top;
        let mut folder = self.follow(&top, before)?;
        self.write_entry(&mut folder, place, &[0; Entry::SIZE])?;
        folder.changed = now();
        if self.next_entry(&folder, 0)?.is_none() {
            self.free_contents(folder.contents, folder.levels)?;
            (folder.contents, folder.levels, folder.size) = (Pointer::NONE, 0, 0);
        }
        let mut way = *way;
        way.length -= 1;
        way.entry = folder;
        self.put_back(&way, false)
    }

    // What everyone else can use.

    pub fn describe(&mut self, path: &Path) -> Result<Entry, Error> {
        self.check_readable()?;
        Ok(self.find(path)?.entry)
    }

    /// The next entry of a folder, and where to go on after it.
    pub fn list(&mut self, path: &Path, place: u64) -> Result<Option<(u64, Entry)>, Error> {
        self.check_readable()?;
        let folder = self.find_folder(path)?.entry;
        self.check_seen(&folder)?;
        let found = self.next_entry(&folder, place)?;
        Ok(found.map(|(place, entry)| (place + 1, entry)))
    }

    /// Reads up to a block, and returns how much there was.
    pub fn read(&mut self, path: &Path, offset: u64, buffer: &mut [u8]) -> Result<usize, Error> {
        self.check_readable()?;
        let entry = self.find(path)?.entry;
        if entry.is_folder() {
            return Err(Error::IsAFolder);
        }
        self.check_seen(&entry)?;
        self.read_contents(&entry, offset, buffer)
    }

    /// Writes to a file, which gets made if it is not there. Without an offset,
    /// it goes at the end. All of it counts at once, or nothing does.
    pub fn write(
        &mut self,
        path: &Path,
        offset: Option<u64>,
        length: u64,
        source: Source,
    ) -> Result<(), Error> {
        self.check_writable()?;
        let result = self.change_file(path, |volume, entry| {
            let start = offset.unwrap_or(entry.size);
            let end = start.checked_add(length).ok_or(Error::Full)?;
            volume.write_contents(entry, start..end, false, source)
        });
        self.finish(result)
    }

    /// Gives a file new contents, instead of all that was in it.
    pub fn replace(&mut self, path: &Path, length: u64, source: Source) -> Result<(), Error> {
        self.check_writable()?;
        let result = self.change_file(path, |volume, entry| {
            volume.free_contents(entry.contents, entry.levels)?;
            (entry.contents, entry.levels, entry.size) = (Pointer::NONE, 0, 0);
            volume.write_contents(entry, 0..length, false, source)
        });
        self.finish(result)
    }

    fn change_file(
        &mut self,
        path: &Path,
        change: impl FnOnce(&mut Self, &mut Entry) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let mut is_new = false;
        let mut way = match self.find(path) {
            Err(Error::NotFound) => {
                let mut way = self.find_folder(&path.parent())?;
                let entry = self.new_entry(Kind::File, path.name(), &way.entry)?;
                self.add_entry(&mut way, entry)?;
                is_new = true;
                way
            }
            way => way?,
        };
        if way.entry.is_folder() {
            return Err(Error::IsAFolder);
        }
        self.check_changed(&way.entry)?;
        change(self, &mut way.entry)?;
        way.entry.changed = now();
        self.put_back(&way, is_new)
    }

    /// What someone makes is theirs, but root also makes things for others.
    fn new_entry(&self, kind: Kind, name: &str, folder: &Entry) -> Result<Entry, Error> {
        self.check_changed(folder)?;
        let mut entry = Entry::new(kind).with_name(name);
        entry.owner = if self.user == User::ROOT {
            folder.owner
        } else {
            self.user
        };
        // A private folder protects what is in it anyway, and that may move.
        entry.rights = folder.rights & rights::SHARED;
        Ok(entry)
    }

    /// Changes whose something is, and what others may do with it.
    pub fn set_rights(
        &mut self,
        path: &Path,
        owner: Option<User>,
        rights: u8,
    ) -> Result<(), Error> {
        self.check_writable()?;
        let result = self.set_rights_at(path, owner, rights);
        self.finish(result)
    }

    fn set_rights_at(&mut self, path: &Path, owner: Option<User>, rights: u8) -> Result<(), Error> {
        let mut way = self.find(path)?;
        let owner = owner.unwrap_or(way.entry.owner);
        let is_same = owner == way.entry.owner;
        if self.user != User::ROOT && !(is_same && self.user == owner) {
            return Err(Error::NotAllowed);
        }
        (way.entry.owner, way.entry.rights) = (owner, rights);
        self.put_back(&way, false)
    }

    pub fn make_folder(&mut self, path: &Path) -> Result<(), Error> {
        self.check_writable()?;
        let result = self.add_folder(path);
        self.finish(result)
    }

    fn add_folder(&mut self, path: &Path) -> Result<(), Error> {
        match self.find(path) {
            Ok(_) => return Err(Error::AlreadyExists),
            Err(Error::NotFound) => {}
            Err(error) => return Err(error),
        }
        let mut way = self.find_folder(&path.parent())?;
        let mut folder = self.new_entry(Kind::Folder, path.name(), &way.entry)?;
        folder.changed = now();
        self.add_entry(&mut way, folder)?;
        self.put_back(&way, true)
    }

    /// Deletes a file or an empty folder.
    pub fn remove(&mut self, path: &Path) -> Result<(), Error> {
        self.check_writable()?;
        let result = self.remove_at(path);
        self.finish(result)
    }

    fn remove_at(&mut self, path: &Path) -> Result<(), Error> {
        let way = self.find(path)?;
        if path.is_top() {
            return Err(Error::BadName);
        }
        let entry = way.entry;
        let folder = self.find(&path.parent())?.entry;
        self.check_changed(&folder)?;
        self.check_changed(&entry)?;
        if entry.is_folder() && self.next_entry(&entry, 0)?.is_some() {
            return Err(Error::NotEmpty);
        }
        self.free_contents(entry.contents, entry.levels)?;
        self.remove_entry(&way)
    }

    /// Moves a file or folder, or gives it another name.
    pub fn move_to(&mut self, from: &Path, to: &Path) -> Result<(), Error> {
        self.check_writable()?;
        let result = self.move_at(from, to);
        self.finish(result)
    }

    fn move_at(&mut self, from: &Path, to: &Path) -> Result<(), Error> {
        let source = self.find(from)?;
        if from.is_top() || to.is_top() {
            return Err(Error::BadName);
        }
        let entry = source.entry;
        match self.find(to) {
            // Only the capital letters of its name change.
            Ok(target) if target.length == source.length && target.is_inside(&source) => {}
            Ok(_) => return Err(Error::AlreadyExists),
            Err(Error::NotFound) => {}
            Err(error) => return Err(error),
        }
        let parent = self.find_folder(&to.parent())?;
        let old_parent = self.find(&from.parent())?.entry;
        for changed in [&old_parent, &entry, &parent.entry] {
            self.check_changed(changed)?;
        }
        if parent.is_inside(&source) {
            return Err(Error::BadName);
        }
        let mut height = 0;
        if entry.is_folder() {
            self.for_all_in(&entry, &mut |_, _, depth| {
                height = height.max(depth);
                Ok(())
            })?;
        }
        if parent.length + 1 + height > MAX_DEPTH {
            return Err(Error::BadName);
        }
        self.remove_entry(&source)?;
        // The folders on the way there may have changed.
        let mut way = self.find_folder(&to.parent())?;
        self.add_entry(&mut way, entry.with_name(to.name()))?;
        self.put_back(&way, true)
    }

    /// The size and the free part, in blocks.
    pub fn space(&self) -> Result<(u32, u32), Error> {
        self.check_readable()?;
        Ok((self.blocks.count(), self.blocks.free()))
    }

    /// Only for tests.
    pub fn newest_header(&self) -> u32 {
        (self.number % u64::from(HEADERS)) as u32
    }

    /// Looks through everything, and compares it with what should be in use.
    /// Only for tests.
    pub fn check(&mut self) {
        let free = self.blocks.free();
        self.forget();
        self.update();
        assert_eq!(self.state, State::Ready);
        assert_eq!(self.blocks.free(), free, "blocks were lost");
    }
}

fn usable_blocks(storage: &Storage) -> u32 {
    storage.blocks().min(MAX_BLOCKS.into()) as u32
}

fn now() -> u64 {
    clock::seconds().unwrap_or(0)
}

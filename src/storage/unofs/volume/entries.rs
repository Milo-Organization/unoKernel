//! What is in folders.

use super::{Volume, Way, now};
use crate::abi::{Error, rights};
use crate::storage::unofs::layout::{ENTRIES, Entry, Kind, Pointer};
use crate::storage::unofs::path::{Path, is_same_name};
use crate::users::User;

impl Volume {
    // Folders.

    /// The first entry at a place or after it, and its own place.
    pub(super) fn next_entry(
        &mut self,
        folder: &Entry,
        place: u64,
    ) -> Result<Option<(u64, Entry)>, Error> {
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

    pub(super) fn find_entry(
        &mut self,
        folder: &Entry,
        name: &str,
    ) -> Result<Option<(u64, Entry)>, Error> {
        let mut place = 0;
        while let Some((found, entry)) = self.next_entry(folder, place)? {
            if is_same_name(entry.name(), name) {
                return Ok(Some((found, entry)));
            }
            place = found + 1;
        }
        Ok(None)
    }

    pub(super) fn check_seen(&self, entry: &Entry) -> Result<(), Error> {
        let may = entry.can_be_seen_by(self.user);
        may.then_some(()).ok_or(Error::NotAllowed)
    }

    pub(super) fn check_changed(&self, entry: &Entry) -> Result<(), Error> {
        let may = entry.can_be_changed_by(self.user);
        may.then_some(()).ok_or(Error::NotAllowed)
    }

    /// Finds something, as long as the user may look into all folders on the way.
    pub(super) fn find(&mut self, path: &Path) -> Result<Way, Error> {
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

    pub(super) fn find_folder(&mut self, path: &Path) -> Result<Way, Error> {
        let way = self.find(path)?;
        if !way.entry.is_folder() {
            return Err(Error::NotAFolder);
        }
        Ok(way)
    }

    /// Puts an entry that changed into its folder, and that one into its own,
    /// all the way to the top.
    pub(super) fn put_back(&mut self, way: &Way, is_new: bool) -> Result<(), Error> {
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

    pub(super) fn write_entry(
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
    pub(super) fn add_entry(&mut self, way: &mut Way, entry: Entry) -> Result<(), Error> {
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
    pub(super) fn remove_entry(&mut self, way: &Way) -> Result<(), Error> {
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

    /// What someone makes is theirs, but root also makes things for others.
    pub(super) fn new_entry(&self, kind: Kind, name: &str, folder: &Entry) -> Result<Entry, Error> {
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
}

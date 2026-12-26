//! What programs can do with files and folders.

use super::{Source, State, Volume, now};
use crate::abi::Error;
use crate::storage::unofs::layout::{Entry, Kind, Pointer};
use crate::storage::unofs::path::{MAX_DEPTH, Path};
use crate::users::User;

impl Volume {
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

    pub(super) fn change_file(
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

    pub(super) fn set_rights_at(
        &mut self,
        path: &Path,
        owner: Option<User>,
        rights: u8,
    ) -> Result<(), Error> {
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

    pub(super) fn add_folder(&mut self, path: &Path) -> Result<(), Error> {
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

    pub(super) fn remove_at(&mut self, path: &Path) -> Result<(), Error> {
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

    pub(super) fn move_at(&mut self, from: &Path, to: &Path) -> Result<(), Error> {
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

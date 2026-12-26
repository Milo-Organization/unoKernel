//! Files on USB sticks and SD cards, which nearly always have FAT or exFAT. Every
//! system knows these, so they are how files get from one to another.
//!
//! Each stick is a folder, called like the stick. exFAT can only be read.

mod changes;
mod folder;
mod format;
mod names;
mod shape;
mod test;
mod volume;

use crate::abi::Error;
use crate::clock;
use crate::drivers::disk::parts::{self, MOST_PARTS, Part};
use crate::process::task;
use crate::storage::unofs::{Entry, EntryKind, Path, Source, is_same_name, is_valid_name};
use crate::util::sync::{SpinGuard, SpinLock};
use folder::Item;
pub use format::format;
use names::Name;
pub use shape::Medium;
pub use volume::Volume;

impl Medium for Part {
    fn sector_size(&self) -> usize {
        self.sector_size
    }

    fn sectors(&self) -> u64 {
        self.sectors
    }

    fn read(&mut self, sector: u64, buffer: &mut [u8]) -> Result<(), Error> {
        Part::read(self, sector, buffer)
    }

    fn write(&mut self, sector: u64, data: &[u8]) -> Result<(), Error> {
        Part::write(self, sector, data)
    }

    fn flush(&mut self) -> Result<(), Error> {
        Part::flush(self)
    }
}

struct Drive {
    name: Name,
    volume: Volume<Part>,
    /// What was read last, so reading on does not look for it again.
    last: Option<(Path, Item)>,
}

struct Drives {
    list: [Option<Drive>; MOST_PARTS],
    /// The number that `parts::changes` had when this looked for them.
    changes: Option<u64>,
}

static DRIVES: SpinLock<Drives> = SpinLock::new(Drives {
    list: [const { None }; MOST_PARTS],
    changes: None,
});

/// Disks are slow, and other tasks can run while someone has this lock.
fn lock() -> SpinGuard<'static, Drives> {
    loop {
        if let Some(mut drives) = DRIVES.try_lock() {
            drives.update();
            return drives;
        }
        task::give_way();
    }
}

impl Drives {
    /// Sticks can come and go at any time.
    fn update(&mut self) {
        let changes = parts::changes();
        if self.changes == Some(changes) {
            return;
        }
        self.changes = Some(changes);
        let parts = parts::list();
        for place in &mut self.list {
            let part = place.as_ref().map(|drive| drive.volume.medium);
            if !parts.contains(&part) {
                *place = None;
            }
        }
        for part in parts.into_iter().flatten() {
            let mut known = self.list.iter().flatten();
            if known.any(|drive| drive.volume.medium == part) {
                continue;
            }
            // Something else, or nothing that can be read.
            let Ok(Some(mut volume)) = Volume::open(part) else {
                continue;
            };
            volume.shape.is_read_only |= part.is_for_starting;
            let name = self.free_name(&mut volume);
            if let Some(place) = self.list.iter_mut().find(|place| place.is_none()) {
                *place = Some(Drive {
                    name,
                    volume,
                    last: None,
                });
            }
        }
    }

    /// Names a stick like the person did, if they did.
    fn free_name(&self, volume: &mut Volume<Part>) -> Name {
        let label = volume.label().ok().flatten();
        let label = label.filter(|name| is_valid_name(name.as_str()) && name.as_str() != "NO NAME");
        let usual = if volume.medium.is_card {
            "SD card"
        } else {
            "USB drive"
        };
        let first = label.unwrap_or_else(|| Name::new(usual.chars()));
        let mut name = first;
        // There are never more than nine.
        for digit in '2'..='9' {
            let mut others = self.list.iter().flatten();
            if !others.any(|other| is_same_name(other.name.as_str(), name.as_str())) {
                break;
            }
            name = Name::new(first.as_str().chars().chain([' ', digit]));
        }
        name
    }

    /// Finds the stick that a path starts with, and the path on it.
    fn find(&mut self, path: &Path) -> Result<(&mut Drive, Path), Error> {
        let mut names = path.names();
        let name = names.next().ok_or(Error::BadName)?;
        let mut rest = Path::TOP;
        for name in names {
            rest = rest.join(name)?;
        }
        let mut drives = self.list.iter_mut().flatten();
        let drive = drives.find(|drive| is_same_name(drive.name.as_str(), name));
        Ok((drive.ok_or(Error::NotFound)?, rest))
    }

    /// Does something to what a path leads to, and has the folder that it is in.
    fn change<R>(
        &mut self,
        path: &Path,
        action: impl FnOnce(&mut Volume<Part>, &Item, &str) -> Result<R, Error>,
    ) -> Result<R, Error> {
        // The sticks themselves stay as they are.
        if path.is_top() || path.parent().is_top() {
            return Err(Error::ReadOnly);
        }
        let (drive, path) = self.find(path)?;
        drive.last = None;
        let folder = drive.volume.find(&path.parent())?;
        if !folder.is_folder {
            return Err(Error::NotAFolder);
        }
        action(&mut drive.volume, &folder, path.name())
    }
}

fn now() -> u64 {
    clock::seconds().unwrap_or(0)
}

/// Is there any stick at all?
pub fn has_drives() -> bool {
    lock().list.iter().any(Option::is_some)
}

pub fn describe(path: &Path) -> Result<Entry, Error> {
    let mut drives = lock();
    let (drive, path) = drives.find(path)?;
    if path.is_top() {
        return Ok(Entry::new(EntryKind::Folder).with_name(drive.name.as_str()));
    }
    Ok(drive.volume.find(&path)?.entry())
}

pub fn list(path: &Path, place: u64) -> Result<Option<(u64, Entry)>, Error> {
    let mut drives = lock();
    if path.is_top() {
        let mut rest = drives.list.iter().enumerate().skip(place as usize);
        return Ok(rest.find_map(|(i, drive)| {
            let entry = Entry::new(EntryKind::Folder);
            let entry = entry.with_name(drive.as_ref()?.name.as_str());
            Some((i as u64 + 1, entry))
        }));
    }
    let (drive, path) = drives.find(path)?;
    let folder = drive.volume.find(&path)?;
    if !folder.is_folder {
        return Err(Error::NotAFolder);
    }
    let mut place = place;
    while let Some(item) = drive.volume.next_item(folder.chain, place)? {
        place = item.last + 1;
        // Windows hides its own things as well. Nobody could open the others.
        if !item.is_hidden && is_valid_name(item.name.as_str()) {
            return Ok(Some((place, item.entry())));
        }
    }
    Ok(None)
}

pub fn read(path: &Path, offset: u64, buffer: &mut [u8]) -> Result<usize, Error> {
    let mut drives = lock();
    let (drive, path) = drives.find(path)?;
    let known = drive.last.filter(|(last, _)| *last == path);
    let item = match known {
        Some((_, item)) => item,
        None => drive.volume.find(&path)?,
    };
    drive.last = Some((path, item));
    drive.volume.read(&item, offset, buffer)
}

pub fn write(path: &Path, offset: Option<u64>, length: u64, source: Source) -> Result<(), Error> {
    lock().change(path, |volume, folder, name| {
        volume.write(folder.chain, name, offset, length, source, now())
    })
}

pub fn replace(path: &Path, length: u64, source: Source) -> Result<(), Error> {
    lock().change(path, |volume, folder, name| {
        volume.replace(folder.chain, name, length, source, now())
    })
}

pub fn make_folder(path: &Path) -> Result<(), Error> {
    lock().change(path, |volume, folder, name| {
        volume.make_folder(folder.chain, name, now())
    })
}

pub fn remove(path: &Path) -> Result<(), Error> {
    lock().change(path, |volume, folder, name| {
        let item = volume.look_up(folder.chain, name)?;
        volume.remove(folder.chain, &item.ok_or(Error::NotFound)?)
    })
}

/// Moves something on the same stick. Returns `None` if it is another one, which
/// needs a copy.
pub fn move_to(from: &Path, to: &Path) -> Result<Option<()>, Error> {
    let first =
        |path: &Path, name: &str| path.names().next().is_some_and(|n| is_same_name(n, name));
    if !from.names().next().is_some_and(|name| first(to, name)) {
        return Ok(None);
    }
    // A folder cannot go into itself.
    let mut inner = to.names();
    let is_inside = from
        .names()
        .all(|name| inner.next().is_some_and(|n| is_same_name(n, name)));
    if is_inside && inner.next().is_some() {
        return Err(Error::BadName);
    }
    lock().change(from, |volume, folder, name| {
        let mut rest = Path::TOP;
        for name in to.names().skip(1) {
            rest = rest.join(name)?;
        }
        if rest.is_top() {
            return Err(Error::AlreadyExists);
        }
        let item = volume.look_up(folder.chain, name)?.ok_or(Error::NotFound)?;
        let to = volume.find(&rest.parent())?;
        if !to.is_folder {
            return Err(Error::NotAFolder);
        }
        volume.move_to(folder.chain, &item, to.chain, rest.name())
    })?;
    Ok(Some(()))
}

/// How much fits onto a stick, and how much of that is free, in bytes.
pub fn space(path: &Path) -> Result<(u64, u64), Error> {
    let mut drives = lock();
    let (drive, _) = drives.find(path)?;
    drive.volume.space()
}

pub fn self_test() {
    names::self_test();
    test::self_test();
}

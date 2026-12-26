//! All files that there are. The kernel's own partition is at the top, and USB
//! sticks and SD cards are folders in `/drives`, which is only there with them.
//!
//! Everything here is done as the user that the running program works for. Sticks
//! do not know users, so everyone who has signed in can use all of them.

use crate::abi::{self, BLOCK_SIZE, Error, rights};
use crate::process::task;
use crate::storage::fat;
use crate::storage::unofs::{self, Entry, EntryKind, Path, Source, is_same_name};
use crate::users::{User, limits};

const DRIVES: &str = "drives";
const USERS: &str = "users";
/// Comes after all places in a real folder. Programs see larger numbers as
/// errors.
const AFTER_ALL: u64 = 1 << 62;

/// The part of a path on the sticks, if it leads there.
fn on_drives(path: &Path) -> Option<Path> {
    let mut names = path.names();
    if !is_same_name(names.next()?, DRIVES) {
        return None;
    }
    // It is shorter than the one before, so all of it fits.
    names.try_fold(Path::TOP, |path, name| path.join(name)).ok()
}

/// The kernel's partition, for the user of the running program.
fn mine() -> impl core::ops::DerefMut<Target = unofs::Volume> {
    unofs::of(task::user())
}

/// Fails if this belongs to people, and the running program may not have that.
fn check(path: &Path) -> Result<(), Error> {
    let first = path.names().next().unwrap_or("");
    if is_same_name(first, USERS) || is_same_name(first, DRIVES) {
        limits::check(abi::limits::FILES)?;
    }
    Ok(())
}

fn check_signed_in() -> Result<(), Error> {
    let is_someone = task::user() != User::NOBODY;
    is_someone.then_some(()).ok_or(Error::NotAllowed)
}

/// On sticks, everyone can change everything.
fn shared(mut entry: Entry) -> Entry {
    entry.rights = rights::SHARED;
    entry
}

pub fn describe(path: &Path) -> Result<Entry, Error> {
    check(path)?;
    match on_drives(path) {
        Some(path) if !path.is_top() => fat::describe(&path).map(shared),
        Some(_) if !fat::has_drives() => Err(Error::NotFound),
        Some(_) => Ok(Entry::new(EntryKind::Folder).with_name(DRIVES)),
        None => mine().describe(path),
    }
}

/// The next entry of a folder, and where to go on after it. Starts at zero.
pub fn list(path: &Path, place: u64) -> Result<Option<(u64, Entry)>, Error> {
    check(path)?;
    if let Some(path) = on_drives(path) {
        let found = fat::list(&path, place)?;
        if found.is_none() && place == 0 && path.is_top() {
            return Err(Error::NotFound);
        }
        return Ok(found);
    }
    if !path.is_top() {
        return mine().list(path, place);
    }
    if place == AFTER_ALL {
        return Ok(None);
    }
    // Without a partition for the kernel, sticks still work.
    let found = match mine().list(path, place) {
        Err(Error::NoStorage) if fat::has_drives() => None,
        found => found?,
    };
    Ok(match found {
        // The sticks hide this one, until someone gives it another name.
        Some((next, entry)) if is_same_name(entry.name(), DRIVES) => return list(path, next),
        None if fat::has_drives() => {
            let entry = Entry::new(EntryKind::Folder).with_name(DRIVES);
            Some((AFTER_ALL, entry))
        }
        found => found,
    })
}

/// Reads a part of a file, and returns how much there was. That can be less than
/// asked for, even if there is more, but it is only zero at the end.
pub fn read(path: &Path, offset: u64, buffer: &mut [u8]) -> Result<usize, Error> {
    check(path)?;
    match on_drives(path) {
        Some(path) => fat::read(&path, offset, buffer),
        None => mine().read(path, offset, buffer),
    }
}

/// Writes to a file, which gets made if it is not there. Without an offset, it
/// goes at the end. On the kernel's partition, all of it counts at once, or
/// nothing does. On a stick, a part can be there if someone pulls it out.
///
/// `source` cannot use files itself.
pub fn write(path: &Path, offset: Option<u64>, length: u64, source: Source) -> Result<(), Error> {
    check(path)?;
    match on_drives(path) {
        Some(path) => check_signed_in().and_then(|()| fat::write(&path, offset, length, source)),
        None => mine().write(path, offset, length, source),
    }
}

/// Gives a file new contents, instead of all that was in it.
pub fn replace(path: &Path, length: u64, source: Source) -> Result<(), Error> {
    check(path)?;
    match on_drives(path) {
        Some(path) => check_signed_in().and_then(|()| fat::replace(&path, length, source)),
        None => mine().replace(path, length, source),
    }
}

pub fn make_folder(path: &Path) -> Result<(), Error> {
    check(path)?;
    match on_drives(path) {
        Some(path) => check_signed_in().and_then(|()| fat::make_folder(&path)),
        None => mine().make_folder(path),
    }
}

/// Deletes a file or an empty folder.
pub fn remove(path: &Path) -> Result<(), Error> {
    check(path)?;
    match on_drives(path) {
        Some(path) => check_signed_in().and_then(|()| fat::remove(&path)),
        None => mine().remove(path),
    }
}

/// Moves a file or folder, or gives it another name. From one disk to another,
/// this only works for files, and has to copy them.
pub fn move_to(from: &Path, to: &Path) -> Result<(), Error> {
    check(from).and_then(|()| check(to))?;
    let is_done = match (on_drives(from), on_drives(to)) {
        (None, None) => return mine().move_to(from, to),
        (Some(from), Some(to)) => {
            check_signed_in()?;
            fat::move_to(&from, &to)?.is_some()
        }
        _ => false,
    };
    if is_done {
        return Ok(());
    }
    copy(from, to)?;
    remove(from)
}

/// Copies a file to a place where there is nothing yet.
pub fn copy(from: &Path, to: &Path) -> Result<(), Error> {
    if describe(from)?.is_folder() {
        return Err(Error::IsAFolder);
    }
    match describe(to) {
        Err(Error::NotFound) => {}
        result => return result.and(Err(Error::AlreadyExists)),
    }
    write(to, None, 0, &mut unofs::from_slice(&[]))?;
    // Each part gets safe on its own, which takes a while on sticks.
    let mut buffer = [0; 4 * BLOCK_SIZE];
    let mut offset = 0;
    loop {
        let result = read(from, offset, &mut buffer).and_then(|count| {
            if task::is_stopping() {
                return Err(Error::Stopping);
            }
            let mut source = unofs::from_slice(&buffer[..count]);
            write(to, Some(offset), count as u64, &mut source).map(|()| count)
        });
        match result {
            Ok(0) => return Ok(()),
            Ok(count) => offset += count as u64,
            Err(error) => {
                // Half a file is worse than none.
                let _ = remove(to);
                return Err(error);
            }
        }
    }
}

/// Changes whose something is, unless that stays the same, and what others may do
/// with it. Sticks have nothing like that.
pub fn set_rights(path: &Path, owner: Option<User>, rights: u8) -> Result<(), Error> {
    check(path)?;
    if on_drives(path).is_some() {
        return Err(Error::UnknownCall);
    }
    mine().set_rights(path, owner, rights)
}

/// How much fits onto the disk that a path is on, and how much of that is free,
/// in bytes.
pub fn space(path: &Path) -> Result<(u64, u64), Error> {
    match on_drives(path) {
        Some(path) if !path.is_top() => fat::space(&path),
        _ => unofs::space(),
    }
}

pub fn self_test() {
    let path = |path| Path::TOP.join(path).expect("the path is fine");
    let on = |place| on_drives(&path(place));
    assert_eq!(on("/drives"), Some(Path::TOP));
    assert_eq!(on("/Drives/STICK/a b/c"), Some(path("/STICK/a b/c")));
    assert_eq!(on("/drives2/x"), None);
    assert_eq!(on("/"), None);
}

//! unoFS, the kernel's file system: files, and folders inside of folders, on the
//! partition that belongs to the kernel.

mod blocks;
mod layout;
mod path;
mod volume;

use crate::abi::{BLOCK_SIZE, Error, rights};
use crate::println;
use crate::process::task;
use crate::users::User;
use crate::util::sync::{SpinGuard, SpinLock};
pub use layout::{Entry, Kind as EntryKind};
pub use path::{Path, is_same_name, is_valid_name};
pub use volume::{Source, State, Volume};

static VOLUME: SpinLock<Volume> = SpinLock::new(Volume::NONE);

/// The kernel itself may do everything.
fn lock() -> SpinGuard<'static, Volume> {
    of(User::ROOT)
}

/// All files, as this user may use them. They are locked for everyone else until
/// this gets dropped.
///
/// The disk is slow, and other tasks can run while someone has this lock, so
/// just waiting for it would be forever.
pub fn of(user: User) -> SpinGuard<'static, Volume> {
    loop {
        if let Some(mut volume) = VOLUME.try_lock() {
            volume.user = user;
            volume.update();
            return volume;
        }
        task::give_way();
    }
}

/// Opens the partition. A new and empty one gets formatted.
pub fn init() {
    match lock().state() {
        State::Missing => println!("unoFS: no disk has a partition for unoKernel"),
        State::Unknown => println!("unoFS: the partition has something else on it, see \"format\""),
        State::ReadOnly => println!("unoFS: damaged, so files can only be read"),
        State::Ready => println!("unoFS: ready"),
    }
}

pub fn state() -> State {
    lock().state()
}

pub fn describe(path: &Path) -> Result<Entry, Error> {
    lock().describe(path)
}

/// The next entry of a folder, and where to go on after it. Starts at zero.
pub fn list(path: &Path, place: u64) -> Result<Option<(u64, Entry)>, Error> {
    lock().list(path, place)
}

/// Reads a part of a file, and returns how much there was. That can be less than
/// asked for, even if there is more, but it is only zero at the end.
pub fn read(path: &Path, offset: u64, buffer: &mut [u8]) -> Result<usize, Error> {
    lock().read(path, offset, buffer)
}

/// Writes to a file, which gets made if it is not there. Without an offset, it
/// goes at the end. All of it counts at once, or nothing does.
///
/// `source` cannot use unoFS itself.
pub fn write(path: &Path, offset: Option<u64>, length: u64, source: Source) -> Result<(), Error> {
    lock().write(path, offset, length, source)
}

/// Gives a file new contents, instead of all that was in it.
pub fn replace(path: &Path, length: u64, source: Source) -> Result<(), Error> {
    lock().replace(path, length, source)
}

/// A source for `write` and `replace` that is in memory.
pub fn from_slice(data: &[u8]) -> impl FnMut(u64, &mut [u8]) -> Result<(), Error> {
    |offset, buffer| {
        buffer.copy_from_slice(&data[offset as usize..][..buffer.len()]);
        Ok(())
    }
}

pub fn make_folder(path: &Path) -> Result<(), Error> {
    lock().make_folder(path)
}

/// Deletes a file or an empty folder.
pub fn remove(path: &Path) -> Result<(), Error> {
    lock().remove(path)
}

/// Moves a file or folder, or gives it another name.
pub fn move_to(from: &Path, to: &Path) -> Result<(), Error> {
    lock().move_to(from, to)
}

/// Changes whose something is, unless that stays the same, and what others may do
/// with it.
pub fn set_rights(path: &Path, owner: Option<User>, rights: u8) -> Result<(), Error> {
    lock().set_rights(path, owner, rights)
}

/// Like `replace`, but nobody except root can ever read the file.
pub fn replace_secret(path: &Path, data: &[u8]) -> Result<(), Error> {
    let mut volume = lock();
    volume.write(path, None, 0, &mut from_slice(&[]))?;
    volume.set_rights(path, Some(User::ROOT), rights::PRIVATE)?;
    volume.replace(path, data.len() as u64, &mut from_slice(data))
}

/// How much fits onto the partition, and how much of that is free, in bytes.
pub fn space() -> Result<(u64, u64), Error> {
    let (total, free) = lock().space()?;
    let size = BLOCK_SIZE as u64;
    Ok((u64::from(total) * size, u64::from(free) * size))
}

/// Deletes everything on the partition.
pub fn format() -> Result<(), Error> {
    lock().format()
}

fn at(path: &str) -> Path {
    Path::TOP.join(path).expect("the path is fine")
}

fn has(path: &str, expected: &[u8]) -> bool {
    let mut buffer = [0; 64];
    read(&at(path), 0, &mut buffer) == Ok(expected.len()) && &buffer[..expected.len()] == expected
}

fn put(path: &str, data: &[u8]) -> Result<(), Error> {
    replace(&at(path), data.len() as u64, &mut from_slice(data))
}

fn append(path: &str, data: &[u8]) -> Result<(), Error> {
    write(&at(path), None, data.len() as u64, &mut from_slice(data))
}

pub fn self_test() {
    path::self_test();
    layout::self_test();
    blocks::self_test();
    // The tests for the disk have left it empty.
    lock().forget();
    assert_eq!(state(), State::Ready);
    let empty = space();
    test_folders();
    test_big_files();
    test_moving();
    test_rights();
    test_full_disk();
    assert_eq!(space(), empty, "blocks were lost");
    test_power_failures();
    test_damage();
    assert_eq!(format(), Ok(()));
    assert_eq!(space(), empty);
    // This stays, for the programs in the tests.
    assert_eq!(make_folder(&at("/tests")), Ok(()));
}

fn test_folders() {
    assert_eq!(describe(&at("/a")).err(), Some(Error::NotFound));
    assert_eq!(make_folder(&at("/a")), Ok(()));
    assert_eq!(make_folder(&at("/A")), Err(Error::AlreadyExists));
    assert_eq!(make_folder(&at("/b/c")), Err(Error::NotFound));
    assert_eq!(make_folder(&Path::TOP), Err(Error::AlreadyExists));
    assert_eq!(put("/a", b"x"), Err(Error::IsAFolder));
    assert_eq!(put("/a/note", b"hello"), Ok(()));
    assert!(has("/A/Note", b"hello"));
    assert_eq!(append("/a/note", b" world"), Ok(()));
    assert!(has("/a/note", b"hello world"));
    assert_eq!(put("/a/note", b"new"), Ok(()));
    assert!(has("/a/note", b"new"));
    assert_eq!(make_folder(&at("/a/note/b")), Err(Error::NotAFolder));
    assert_eq!(remove(&at("/a")), Err(Error::NotEmpty));
    assert_eq!(remove(&Path::TOP), Err(Error::BadName));

    // As deep as it gets, with a file at the bottom.
    let mut path = at("/a");
    for _ in 2..path::MAX_DEPTH {
        path = path.join("deeper").expect("it is not too deep");
        assert_eq!(make_folder(&path), Ok(()));
    }
    let bottom = path.join("file").expect("it is not too deep");
    let write_there = write(&bottom, None, 2, &mut from_slice(b"ok"));
    assert_eq!(write_there, Ok(()));
    lock().check();
    assert!(has(bottom.as_str(), b"ok"));

    // More than one block of entries, with holes that get used again.
    assert_eq!(make_folder(&at("/many")), Ok(()));
    let digits = |i: u32| [b'0' + (i / 10) as u8, b'0' + (i % 10) as u8];
    let numbered = |i: u32| {
        let digits = digits(i);
        let name = str::from_utf8(&digits).expect("it is ASCII");
        at("/many").join(name).expect("it is fine")
    };
    for i in 0..70 {
        let result = write(&numbered(i), None, 2, &mut from_slice(&digits(i)));
        assert_eq!(result, Ok(()));
    }
    let size = describe(&at("/many")).map(|entry| entry.size);
    for i in (0..70).step_by(2) {
        assert_eq!(remove(&numbered(i)), Ok(()));
    }
    for i in (0..70).step_by(2) {
        let result = write(&numbered(i), None, 2, &mut from_slice(&digits(i)));
        assert_eq!(result, Ok(()));
    }
    assert_eq!(describe(&at("/many")).map(|entry| entry.size), size);
    lock().check();
    let (mut place, mut count) = (0, 0);
    while let Some((next, _)) = list(&at("/many"), place).expect("it can be read") {
        (place, count) = (next, count + 1);
    }
    assert_eq!(count, 70);
    for i in 0..70 {
        assert!(has(numbered(i).as_str(), &digits(i)));
        assert_eq!(remove(&numbered(i)), Ok(()));
    }
    assert_eq!(remove(&at("/many")), Ok(()));

    assert_eq!(remove(&bottom), Ok(()));
    while !path.is_top() {
        if path == at("/a") {
            assert_eq!(remove(&at("/a/note")), Ok(()));
        }
        assert_eq!(remove(&path), Ok(()));
        path = path.parent();
    }
    lock().check();
}

/// What is at an offset of the big file in the tests.
fn pattern(offset: u64) -> u8 {
    (offset * 7 + offset / 256 + offset / 65536) as u8
}

fn test_big_files() {
    const SIZE: u64 = 2 * 1024 * 1024 + 5000; // needs two levels of pointers

    let path = at("/big");
    let fill = |start: u64| {
        move |offset: u64, buffer: &mut [u8]| {
            let places = (start + offset..).zip(buffer);
            places.for_each(|(offset, byte)| *byte = pattern(offset));
            Ok(())
        }
    };
    let check = |size: u64| {
        let mut buffer = [0; 3000];
        let mut offset = 0;
        loop {
            let count = read(&path, offset, &mut buffer).expect("it can be read");
            if count == 0 {
                break;
            }
            let mut places = (offset..).zip(&buffer[..count]);
            let bad = places.find(|&(offset, &byte)| byte != pattern(offset));
            assert_eq!(bad, None);
            offset += count as u64;
        }
        assert_eq!(offset, size);
    };
    assert_eq!(replace(&path, SIZE, &mut fill(0)), Ok(()));
    check(SIZE);
    lock().check();
    // A part in the middle that starts and ends inside of blocks.
    assert_eq!(write(&path, Some(5000), 20_000, &mut fill(5000)), Ok(()));
    check(SIZE);
    // It grows from no levels to one in small steps.
    assert_eq!(replace(&path, 0, &mut fill(0)), Ok(()));
    for step in 0..7 {
        let start = step * 1500;
        assert_eq!(write(&path, None, 1500, &mut fill(start)), Ok(()));
        check(start + 1500);
    }
    // What nobody wrote is zero, and needs no space.
    assert_eq!(remove(&path), Ok(()));
    let far = 1 << 30;
    let before = space().expect("it is there").1;
    assert_eq!(write(&path, Some(far), 1, &mut from_slice(b"x")), Ok(()));
    let after = space().expect("it is there").1;
    assert!(before - after < 64 * 1024);
    let mut buffer = [7; 100];
    assert_eq!(read(&path, 12345, &mut buffer), Ok(100));
    assert_eq!(buffer, [0; 100]);
    assert_eq!(read(&path, far - 10, &mut buffer), Ok(10));
    assert_eq!(read(&path, far, &mut buffer), Ok(1));
    assert_eq!(buffer[0], b'x');
    assert_eq!(read(&path, u64::MAX, &mut buffer), Ok(0));
    let result = write(&path, Some(u64::MAX), 2, &mut from_slice(b"xy"));
    assert_eq!(result, Err(Error::Full));
    // If the new contents cannot be read, the old ones stay.
    let mut failing = |offset: u64, _: &mut [u8]| match offset {
        0 => Ok(()),
        _ => Err(Error::BadAddress),
    };
    assert_eq!(put("/big", b"old"), Ok(()));
    let result = replace(&path, 10_000, &mut failing);
    assert_eq!(result, Err(Error::BadAddress));
    assert!(has("/big", b"old"));
    assert_eq!(remove(&path), Ok(()));
    lock().check();
}

fn test_moving() {
    for folder in ["/from", "/from/inner", "/to"] {
        assert_eq!(make_folder(&at(folder)), Ok(()));
    }
    assert_eq!(put("/from/inner/file", b"moved"), Ok(()));
    let go = |from: &str, to: &str| move_to(&at(from), &at(to));
    assert_eq!(go("/from", "/from/inner/x"), Err(Error::BadName));
    assert_eq!(go("/from", "/to"), Err(Error::AlreadyExists));
    assert_eq!(go("/from/nothing", "/to/x"), Err(Error::NotFound));
    assert_eq!(go("/from/inner", "/nowhere/x"), Err(Error::NotFound));
    assert_eq!(go("/", "/to/x"), Err(Error::BadName));
    assert_eq!(go("/from/inner", "/to/new"), Ok(()));
    assert!(has("/to/new/file", b"moved"));
    assert_eq!(go("/from", "/From"), Ok(()));
    let name = describe(&at("/from")).map(|entry| entry.name() == "From");
    assert_eq!(name, Ok(true));

    // It must not get too deep that way.
    let mut path = at("/from");
    for _ in 1..path::MAX_DEPTH - 1 {
        path = path.join("d").expect("it is not too deep");
        assert_eq!(make_folder(&path), Ok(()));
    }
    let end = path.join("new").expect("it is not too deep");
    assert_eq!(move_to(&at("/to/new"), &end), Err(Error::BadName));
    let end = path.join("file").expect("it is not too deep");
    assert_eq!(move_to(&at("/to/new/file"), &end), Ok(()));
    lock().check();
    assert_eq!(remove(&end), Ok(()));
    while !path.is_top() {
        assert_eq!(remove(&path), Ok(()));
        path = path.parent();
    }
    assert_eq!(remove(&at("/to/new")), Ok(()));
    assert_eq!(remove(&at("/to")), Ok(()));
}

/// Three users and the files of one of them.
fn test_rights() {
    let [me, other] = [User(1), User(2)];
    let make = |user: User, path| of(user).make_folder(&at(path));
    let put = |user: User, path, data: &[u8]| {
        of(user).replace(&at(path), data.len() as u64, &mut from_slice(data))
    };
    let get = |user: User, path| {
        let count = of(user).read(&at(path), 0, &mut [0; 8]);
        count.map(|count| assert_eq!(count, 3))
    };
    let refused = Err(Error::NotAllowed);
    let owner = |path| describe(&at(path)).map(|entry| (entry.owner, entry.rights));

    // The top folder belongs to root, and everyone can look at it.
    assert_eq!(make(me, "/home"), refused);
    assert_eq!(make_folder(&at("/home")), Ok(()));
    assert_eq!(set_rights(&at("/home"), Some(me), rights::PRIVATE), Ok(()));
    assert_eq!(put(me, "/home/a", b"one"), Ok(()));
    assert_eq!(owner("/home/a"), Ok((me, rights::READ)));
    // What root makes there is for the owner of the folder.
    assert_eq!(put(User::ROOT, "/home/b", b"two"), Ok(()));
    assert_eq!(owner("/home/b"), Ok((me, rights::READ)));
    assert_eq!(get(me, "/home/a"), Ok(()));

    // Nobody else gets in, however they try.
    for user in [other, User::NOBODY] {
        assert_eq!(get(user, "/home/a"), refused);
        assert_eq!(get(user, "/home/nothing"), refused);
        assert_eq!(put(user, "/home/a", b""), refused);
        assert_eq!(put(user, "/home/c", b""), refused);
        assert_eq!(make(user, "/home/c"), refused);
        assert_eq!(
            of(user).list(&at("/home"), 0).err(),
            Some(Error::NotAllowed)
        );
        assert_eq!(
            of(user).describe(&at("/home/a")).err(),
            Some(Error::NotAllowed)
        );
        assert_eq!(of(user).remove(&at("/home/a")), refused);
        assert_eq!(of(user).move_to(&at("/home/a"), &at("/x")), refused);
        assert_eq!(of(user).move_to(&at("/home"), &at("/x")), refused);
        let taken = of(user).set_rights(&at("/home"), None, rights::SHARED);
        assert_eq!(taken, refused);
        let taken = of(user).set_rights(&at("/home"), Some(user), 0);
        assert_eq!(taken, refused);
    }
    // Not even the owner can move the folder out of the one of root, or give
    // things to others.
    assert_eq!(of(me).move_to(&at("/home"), &at("/x")), refused);
    let given = of(me).set_rights(&at("/home/a"), Some(other), 0);
    assert_eq!(given, refused);

    // Others can read this one, and work in the shared one.
    assert_eq!(of(me).set_rights(&at("/home"), None, rights::READ), Ok(()));
    assert_eq!(get(other, "/home/a"), Ok(()));
    assert_eq!(put(other, "/home/a", b""), refused);
    assert_eq!(make(me, "/home/all"), Ok(()));
    assert_eq!(
        of(me).set_rights(&at("/home/all"), None, rights::SHARED),
        Ok(())
    );
    assert_eq!(put(User::NOBODY, "/home/all/n", b""), refused);
    assert_eq!(put(other, "/home/all/x", b"new"), Ok(()));
    assert_eq!(owner("/home/all/x"), Ok((other, rights::SHARED)));
    assert_eq!(put(me, "/home/all/x", b"newer"), Ok(()));
    assert_eq!(
        of(other).move_to(&at("/home/a"), &at("/home/all/a")),
        refused
    );
    // A folder that belongs to root stays, even in one of mine.
    assert_eq!(set_rights(&at("/home/b"), Some(User::ROOT), 0), Ok(()));
    assert_eq!(of(me).remove(&at("/home/b")), refused);
    for path in ["/home/all/x", "/home/all", "/home/a"] {
        assert_eq!(of(me).remove(&at(path)), Ok(()));
    }

    assert_eq!(replace_secret(&at("/secret"), b"key"), Ok(()));
    assert_eq!(get(me, "/secret"), refused);
    assert_eq!(get(User::ROOT, "/secret"), Ok(()));
    // Rights are kept on the disk.
    lock().forget();
    assert_eq!(owner("/secret"), Ok((User::ROOT, rights::PRIVATE)));
    for path in ["/home/b", "/home", "/secret"] {
        assert_eq!(remove(&at(path)), Ok(()));
    }
}

fn test_full_disk() {
    let (_, free) = space().expect("it is there");
    let mut zeros = |_: u64, buffer: &mut [u8]| {
        buffer.fill(1);
        Ok(())
    };
    assert_eq!(put("/small", b"stays"), Ok(()));
    let result = replace(&at("/huge"), free, &mut zeros);
    assert_eq!(result, Err(Error::Full));
    assert_eq!(describe(&at("/huge")).err(), Some(Error::NotFound));
    let mut count = 0;
    while write(&at("/huge"), None, 64 * 1024, &mut zeros).is_ok() {
        count += 1;
    }
    while write(&at("/huge"), None, 4096, &mut zeros).is_ok() {}
    assert!(count * 64 * 1024 > free / 2);
    lock().check();
    assert!(has("/small", b"stays"));
    assert_eq!(remove(&at("/small")), Ok(()));
    assert_eq!(remove(&at("/huge")), Ok(()));
}

/// Turns the disk off after every possible number of writes. Afterwards, either
/// all of a change has to be there, or nothing.
fn test_power_failures() {
    assert_eq!(make_folder(&at("/p")), Ok(()));
    assert_eq!(make_folder(&at("/q")), Ok(()));
    assert_eq!(put("/p/file", b"old"), Ok(()));
    let mut is_done = false;
    let mut writes = 0;
    while !is_done {
        lock().writes_left = Some(writes);
        let mut new = |_: u64, buffer: &mut [u8]| {
            buffer.fill(b'n');
            Ok(())
        };
        is_done = replace(&at("/p/file"), 30_000, &mut new).is_ok();
        lock().writes_left = None;
        lock().check();
        if is_done {
            let size = describe(&at("/p/file")).map(|entry| entry.size);
            assert_eq!(size, Ok(30_000));
        } else {
            assert!(has("/p/file", b"old"), "after {writes} writes");
        }
        writes += 1;
    }
    assert!((8..40).contains(&writes), "{writes}");

    is_done = false;
    writes = 0;
    while !is_done {
        lock().writes_left = Some(writes);
        is_done = move_to(&at("/p/file"), &at("/q/file")).is_ok();
        lock().writes_left = None;
        lock().check();
        // It is never in both, and never in neither.
        assert_eq!(describe(&at("/p/file")).is_ok(), !is_done);
        assert_eq!(describe(&at("/q/file")).is_ok(), is_done);
        writes += 1;
    }
    assert_eq!(remove(&at("/q/file")), Ok(()));
}

/// Changes blocks behind the back of the file system.
fn test_damage() {
    let storage = crate::drivers::disk::storage().expect("there is a disk for tests");
    assert_eq!(make_folder(&at("/d")), Ok(()));
    assert_eq!(put("/d/file", b"contents"), Ok(()));
    assert_eq!(put("/other", b"fine"), Ok(()));

    let damage = |block: u32| {
        let mut data = [0; BLOCK_SIZE];
        assert_eq!(storage.read(block.into(), &mut data), Ok(()));
        data[5] ^= 0x10;
        assert_eq!(storage.write(block.into(), &data), Ok(()));
        lock().forget();
    };
    let file = describe(&at("/d/file"))
        .expect("it is there")
        .contents
        .block;
    damage(file);
    assert_eq!(state(), State::Ready);
    let mut buffer = [0; 10];
    let result = read(&at("/d/file"), 0, &mut buffer);
    assert_eq!(result, Err(Error::Damaged));
    assert!(has("/other", b"fine"));
    // Giving it new contents helps.
    assert_eq!(put("/d/file", b"again"), Ok(()));
    assert!(has("/d/file", b"again"));

    let folder = describe(&at("/d")).expect("it is there").contents.block;
    damage(folder);
    assert_eq!(state(), State::ReadOnly);
    assert!(has("/other", b"fine"));
    assert_eq!(put("/other", b"new"), Err(Error::Damaged));
    assert_eq!(describe(&at("/d/file")).err(), Some(Error::Damaged));
    damage(folder); // the same change again undoes it
    assert_eq!(state(), State::Ready);
    assert!(has("/d/file", b"again"));

    // Without the newest header, the one before it counts.
    assert_eq!(put("/other", b"newest"), Ok(()));
    let newest = lock().newest_header();
    damage(newest);
    assert!(has("/other", b"fine"));
    damage(1 - newest);
    assert_eq!(state(), State::Unknown);
    assert_eq!(put("/other", b"x"), Err(Error::NotFormatted));
    assert_eq!(describe(&at("/other")).err(), Some(Error::NotFormatted));
}

//! Programs that run in the background from the start of the device on. They work for
//! root, so they go on when people sign in and out. Only those that came with the
//! system can do that, because nobody except root can have changed them.

use super::{program, task};
use crate::abi::{BLOCK_SIZE, Error};
use crate::println;
use crate::storage::unofs::{self, Path, is_same_name};
use crate::users::{self, User, lock_changes};
use crate::util::sync::SpinLock;
use crate::util::text::Text;

const FILE: &str = "/background.txt";
const MOST: usize = 8;

/// A program, and what it gets as its argument.
#[derive(Clone, Copy)]
struct Kept {
    name: Text,
    argument: Text,
    /// The number of its task, as long as it runs.
    task: Option<u64>,
}

static ALL: SpinLock<[Option<Kept>; MOST]> = SpinLock::new([None; MOST]);

fn parse(line: &str) -> Option<Kept> {
    let (name, argument) = line.split_once(' ').unwrap_or((line, ""));
    (!name.is_empty()).then(|| Kept {
        name: Text::new(name.chars()),
        argument: Text::new(argument.chars()),
        task: None,
    })
}

/// Starts all of them. The kernel's prompt does this before anyone signs in.
pub fn start_all() {
    let mut buffer = [0; BLOCK_SIZE];
    let count = Path::TOP
        .join(FILE)
        .and_then(|path| unofs::read(&path, 0, &mut buffer))
        .unwrap_or(0);
    let lines = str::from_utf8(&buffer[..count]).unwrap_or("").lines();
    let mut all = [None; MOST];
    for (place, mut kept) in all.iter_mut().zip(lines.filter_map(parse)) {
        let started = program::start_background(kept.name.as_str(), kept.argument.as_str());
        match started {
            Ok(id) => kept.task = Some(id),
            Err(error) => println!("{}: {error}", kept.name.as_str()),
        }
        *place = Some(kept);
    }
    *ALL.lock() = all;
}

/// Starts a program now, and with the device from now on. If it runs already,
/// nothing changes except its argument for the next time.
pub fn keep(name: &str, argument: &str) -> Result<u64, Error> {
    check(name, argument)?;
    let _guard = lock_changes();
    let mut all = *ALL.lock();
    let place = find(&all, name).or_else(|| all.iter().position(Option::is_none));
    let place = place.ok_or(Error::Full)?;
    let running = all[place].and_then(|kept| kept.task);
    let running = running.filter(|&id| task::account_of(id).is_some());
    let id = match running {
        Some(id) => id,
        None => program::start_background(name, argument)?,
    };
    all[place] = Some(Kept {
        name: Text::new(name.chars()),
        argument: Text::new(argument.chars()),
        task: Some(id),
    });
    // It can still run until the device gets turned off if this fails.
    *ALL.lock() = all;
    store(&all).map(|()| id)
}

/// Stops a program, and does not start it with the device any more.
pub fn forget(name: &str) -> Result<(), Error> {
    check(name, "")?;
    let _guard = lock_changes();
    let mut all = *ALL.lock();
    let place = find(&all, name).ok_or(Error::NotFound)?;
    let kept = all[place].take();
    *ALL.lock() = all;
    let stored = store(&all);
    if let Some(id) = kept.and_then(|kept| kept.task) {
        // It may have ended by itself.
        let _ = task::stop(id, None);
    }
    stored
}

fn check(name: &str, argument: &str) -> Result<(), Error> {
    if task::user() != User::ROOT {
        return Err(Error::NotAllowed);
    }
    // They have to be the same after someone has read them from the file.
    let is_kept = |text: &str| Text::new(text.chars()).as_str() == text;
    let is_right = !name.contains(' ') && is_kept(name) && is_kept(argument);
    is_right.then_some(()).ok_or(Error::BadArgument)
}

fn find(all: &[Option<Kept>; MOST], name: &str) -> Option<usize> {
    let is_it = |kept: Kept| is_same_name(kept.name.as_str(), name);
    all.iter().position(|kept| kept.is_some_and(is_it))
}

fn store(all: &[Option<Kept>; MOST]) -> Result<(), Error> {
    let mut data = [0; MOST * 162];
    let mut length = 0;
    for kept in all.iter().flatten() {
        for part in [kept.name.as_str(), " ", kept.argument.as_str(), "\n"] {
            data[length..][..part.len()].copy_from_slice(part.as_bytes());
            length += part.len();
        }
    }
    users::if_there(unofs::replace_secret(
        &Path::TOP.join(FILE)?,
        &data[..length],
    ))
}

pub fn self_test() {
    let line = parse("tailscale run now").expect("it is fine");
    assert_eq!(line.name.as_str(), "tailscale");
    assert_eq!(line.argument.as_str(), "run now");
    assert!(parse("").is_none());
    // Only what came with the system may do this.
    assert_eq!(keep("/programs/other", ""), Err(Error::NotFound));
    assert_eq!(keep("two words", ""), Err(Error::BadArgument));
    assert_eq!(forget("other"), Err(Error::NotFound));

    let id = keep("test", "sleep").expect("the tests came with the system");
    assert_eq!(keep("TEST", "sleep"), Ok(id));
    let mut buffer = [0; 64];
    let path = Path::TOP.join(FILE).expect("the path is fine");
    let count = unofs::read(&path, 0, &mut buffer).expect("it was just written");
    assert_eq!(&buffer[..count], b"TEST sleep\n");
    assert_eq!(task::account_of(id), Some((User::ROOT, false, 0)));
    assert_eq!(forget("test"), Ok(()));
    task::wait_for(None, || task::account_of(id).is_none());
    assert_eq!(unofs::remove(&path), Ok(()));
}

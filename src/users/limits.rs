//! What single programs may not do, for whoever starts them. The person can take
//! the network, sound, files or sudo from a program that they do not trust much.
//!
//! A limit belongs to the name of a program that came with the system, or to the
//! file of any other. Whatever a limited program starts has the same limits, so
//! that it cannot send others. Root may do everything, as always.

use crate::abi::{Error, LimitInfo, MAX_PATH, limits};
use crate::process::{program, task};
use crate::storage::files;
use crate::storage::unofs::{self, Path, is_same_name};
use crate::users::User;
use crate::util::sync::SpinLock;
use core::fmt::Write;

const FILE: &str = "/limits.txt";
const MOST: usize = 32;
/// The words in a line of the file, and the longest one with all of them.
const WORDS: [(&str, u32); 4] = [
    ("network", limits::NETWORK),
    ("sound", limits::SOUND),
    ("files", limits::FILES),
    ("sudo", limits::SUDO),
];
const MAX_LINE: usize = 24 + 1 + MAX_PATH + 1;

#[derive(Clone, Copy)]
struct Limit {
    /// These numbers from `abi::limits` together. Zero for a free place.
    what: u32,
    program: [u8; MAX_PATH],
    length: usize,
}

impl Limit {
    const FREE: Self = Self {
        what: 0,
        program: [0; MAX_PATH],
        length: 0,
    };

    fn new(program: &str, what: u32) -> Option<Self> {
        let mut limit = Self {
            what,
            length: program.len(),
            ..Self::FREE
        };
        let bytes = limit.program.get_mut(..program.len())?;
        bytes.copy_from_slice(program.as_bytes());
        Some(limit)
    }

    fn program(&self) -> &str {
        str::from_utf8(&self.program[..self.length]).unwrap_or("")
    }
}

/// The same as in the file, so that starting a program does not have to read it.
static ALL: SpinLock<[Limit; MOST]> = SpinLock::new([Limit::FREE; MOST]);

/// Reads the limits. Lines that make no sense do not count.
pub fn init() {
    let Ok(path) = Path::TOP.join(FILE) else {
        return;
    };
    let mut buffer = [0; MOST * MAX_LINE];
    let mut length = 0;
    while let Ok(count @ 1..) = unofs::read(&path, length as u64, &mut buffer[length..]) {
        length += count;
    }
    let mut all = ALL.lock();
    *all = [Limit::FREE; MOST];
    let lines = str::from_utf8(&buffer[..length]).unwrap_or("").lines();
    for (place, limit) in all.iter_mut().zip(lines.filter_map(parse)) {
        *place = limit;
    }
}

fn parse(line: &str) -> Option<Limit> {
    let (words, program) = line.split_once(' ')?;
    let mut what = 0;
    for word in words.split(',') {
        what |= WORDS.iter().find(|(name, _)| *name == word)?.1;
    }
    Limit::new(program, what)
}

/// The limits of a program with this name, or of one from this file.
pub fn of(name: &str, origin: Option<&Path>) -> u32 {
    let program = origin.map_or(name, |path| path.as_str());
    let all = ALL.lock();
    let mut all = all.iter().filter(|limit| limit.what != 0);
    all.find(|limit| is_same_name(limit.program(), program))
        .map_or(0, |limit| limit.what)
}

/// Fails if the running program may not do this.
pub fn check(what: u32) -> Result<(), Error> {
    let is_fine = task::limits() & what == 0 || task::user() == User::ROOT;
    is_fine.then_some(()).ok_or(Error::NotAllowed)
}

/// Describes a limit for programs. The first place is zero.
pub fn describe(place: u64) -> Result<LimitInfo, Error> {
    let place = usize::try_from(place).map_err(|_| Error::NotFound)?;
    let all = ALL.lock();
    let mut all = all.iter().filter(|limit| limit.what != 0);
    let limit = all.nth(place).ok_or(Error::NotFound)?;
    Ok(LimitInfo {
        what: limit.what,
        program_length: limit.length as u32,
        program: limit.program,
    })
}

/// Takes something from a program, or gives it back. That counts when the program
/// starts the next time. This is only for root.
pub fn change(program: &str, what: u32, is_taken: bool) -> Result<(), Error> {
    if task::user() != User::ROOT {
        return Err(Error::NotAllowed);
    }
    if what & !limits::ALL != 0 {
        return Err(Error::BadArgument);
    }
    let mut names = program::names();
    let mut limit = match names.find(|name| name.as_str().eq_ignore_ascii_case(program)) {
        Some(name) => Limit::new(name.as_str(), what),
        None => {
            let path = program::path_of(program)?;
            // Limits of one that is gone can go too.
            if is_taken && files::describe(&path)?.is_folder() {
                return Err(Error::IsAFolder);
            }
            Limit::new(path.as_str(), what)
        }
    }
    .ok_or(Error::BadName)?;
    let _guard = super::saved::lock_changes();
    let mut new = *ALL.lock();
    let is_same = |old: &Limit| old.what != 0 && is_same_name(old.program(), limit.program());
    let place = new.iter().position(is_same);
    let place = place.or_else(|| new.iter().position(|old| old.what == 0));
    let place = place.ok_or(Error::Full)?;
    let old = new[place].what;
    limit.what = if is_taken { old | what } else { old & !what };
    new[place] = limit;
    super::if_there(store(&new))?;
    *ALL.lock() = new;
    Ok(())
}

fn store(all: &[Limit; MOST]) -> Result<(), Error> {
    let mut text = Text {
        bytes: [0; MOST * MAX_LINE],
        length: 0,
    };
    for limit in all.iter().filter(|limit| limit.what != 0) {
        write_line(limit, &mut text).map_err(|_| Error::Full)?;
    }
    let data = &mut unofs::from_slice(&text.bytes[..text.length]);
    unofs::replace(&Path::TOP.join(FILE)?, text.length as u64, data)
}

fn write_line(limit: &Limit, text: &mut Text) -> core::fmt::Result {
    let mut between = "";
    for (word, _) in WORDS.iter().filter(|(_, bit)| limit.what & bit != 0) {
        write!(text, "{between}{word}")?;
        between = ",";
    }
    writeln!(text, " {}", limit.program())
}

struct Text {
    bytes: [u8; MOST * MAX_LINE],
    length: usize,
}

impl Write for Text {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.length + text.len();
        let part = self.bytes.get_mut(self.length..end);
        part.ok_or(core::fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.length = end;
        Ok(())
    }
}

/// Needs root and unoFS, and leaves no limits.
pub fn self_test() {
    let find = |place| describe(place).map(|info| info.what);
    assert_eq!(find(0), Err(Error::NotFound));
    assert_eq!(
        change("no such program", limits::SOUND, true),
        Err(Error::NotFound)
    );
    assert_eq!(
        change("test", limits::ALL + 1, true),
        Err(Error::BadArgument)
    );
    assert_eq!(change("TEST", limits::ALL, true), Ok(()));
    let path = Path::TOP.join("/users/my tool").expect("the path is fine");
    let empty = &mut unofs::from_slice(&[]);
    assert_eq!(unofs::replace(&path, 0, empty), Ok(()));
    let two = limits::FILES | limits::SOUND;
    // Each change leaves the others as they are.
    for (what, is_taken) in [
        (limits::ALL, true),
        (two, false),
        (limits::ALL ^ two, false),
    ] {
        assert_eq!(change("/users/x/../my tool", what, is_taken), Ok(()));
    }
    for what in [limits::FILES, limits::SOUND] {
        assert_eq!(change("/users/my tool", what, true), Ok(()));
    }
    // They are the same after a restart.
    *ALL.lock() = [Limit::FREE; MOST];
    init();
    assert_eq!((find(0), find(1)), (Ok(limits::ALL), Ok(two)));
    assert_eq!(of("test", None), limits::ALL);
    assert_eq!(of("test", Some(&path)), two);
    assert_eq!((of("my tool", None), of("", None)), (0, 0));
    // One that is gone can still lose its limits.
    assert_eq!(unofs::remove(&path), Ok(()));
    assert_eq!(change("/users/my tool", limits::ALL, false), Ok(()));
    assert_eq!(change("test", limits::ALL, false), Ok(()));
    assert_eq!(find(0), Err(Error::NotFound));
    for wrong in ["", "network", "network,,sudo x", "all x"] {
        assert!(parse(wrong).is_none(), "{wrong}");
    }
}

//! Paths, like `/notes/today.txt`. They say where a file or folder is.

use crate::abi::{Error, MAX_NAME, MAX_PATH};
use core::fmt;

/// How many folders can be inside of each other.
pub const MAX_DEPTH: usize = 16;

/// A path from the top folder, without any detours.
#[derive(Clone, Copy)]
pub struct Path {
    bytes: [u8; MAX_PATH],
    /// Zero for the top folder.
    length: usize,
}

/// Is this something that a file or folder can be called?
pub fn is_valid_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && name.len() <= MAX_NAME
        && !name.contains(|c: char| c == '/' || c.is_control())
}

/// Capital letters do not matter.
pub fn is_same_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

impl Path {
    pub const TOP: Self = Self {
        bytes: [0; MAX_PATH],
        length: 0,
    };

    /// Follows a path that starts at this folder, or at the top if it starts
    /// with a slash. A dot stays in a folder, and two dots leave it.
    pub fn join(&self, path: &str) -> Result<Self, Error> {
        let mut result = if path.starts_with('/') {
            Self::TOP
        } else {
            *self
        };
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => result = result.parent(),
                name => result.push(name)?,
            }
        }
        Ok(result)
    }

    fn push(&mut self, name: &str) -> Result<(), Error> {
        let end = self.length + 1 + name.len();
        if !is_valid_name(name) || end > MAX_PATH || self.names().count() == MAX_DEPTH {
            return Err(Error::BadName);
        }
        self.bytes[self.length] = b'/';
        self.bytes[self.length + 1..end].copy_from_slice(name.as_bytes());
        self.length = end;
        Ok(())
    }

    /// The folder that this is in. The top folder is in itself.
    pub fn parent(&self) -> Self {
        let mut parent = *self;
        parent.length = self.as_slice().rfind('/').unwrap_or(0);
        parent
    }

    /// The last part. The top folder has no name.
    pub fn name(&self) -> &str {
        self.as_slice().rsplit('/').next().unwrap_or("")
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.as_slice().split('/').skip(1)
    }

    pub fn is_top(&self) -> bool {
        self.length == 0
    }

    fn as_slice(&self) -> &str {
        // Only whole names get in, so this never fails.
        str::from_utf8(&self.bytes[..self.length]).unwrap_or("")
    }

    pub fn as_str(&self) -> &str {
        if self.is_top() { "/" } else { self.as_slice() }
    }
}

impl PartialEq for Path {
    fn eq(&self, other: &Self) -> bool {
        // There can be anything after the end.
        self.as_slice() == other.as_slice()
    }
}

impl Eq for Path {}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for Path {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

pub fn self_test() {
    let from = |start: &str, path: &str| Path::TOP.join(start)?.join(path);
    for (start, path, expected) in [
        ("/", "", "/"),
        ("/", "a", "/a"),
        ("/a/b", "../c//./d/", "/a/c/d"),
        ("/a/b", "/x", "/x"),
        ("/a", "../../..", "/"),
        ("a b", "ö", "/a b/ö"),
    ] {
        let result = from(start, path);
        assert!(result.is_ok_and(|result| result.as_str() == expected));
    }
    let long = [b'x'; MAX_NAME + 1];
    let long = str::from_utf8(&long).expect("it is ASCII");
    assert!(from("/", &long[1..]).is_ok());
    assert_eq!(from("/", long), Err(Error::BadName));
    assert_eq!(from("/", "a\nb"), Err(Error::BadName));
    let mut path = Path::TOP;
    for _ in 0..MAX_DEPTH {
        path = path.join("x").expect("it is not too deep");
    }
    assert_eq!(path.join("x"), Err(Error::BadName));
    assert_eq!(from("/a/long name", ".."), Path::TOP.join("a"));
    assert_eq!(path.parent().join("y").map(|p| p.names().count()), Ok(16));
}

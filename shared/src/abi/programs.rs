//! Programs, and what they can wait for.

pub const FOREVER: u64 = u64::MAX;

pub const PAGE_SIZE: usize = 4096;

/// What `PROTECT` can do.
pub mod access {
    #![allow(dead_code, reason = "only programs need all of these")]

    /// Any use ends the program. This can catch a stack that gets too big.
    pub const NOTHING: u64 = 0;
    pub const READ: u64 = 1;
    /// What all pages start with.
    pub const WRITE: u64 = 2;
    pub const RUN: u64 = 3;
}

/// A program to start, and what it uses instead of the screen and the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct StartInfo {
    /// The address and length of its name.
    pub name: [u64; 2],
    /// The address and length of its argument.
    pub argument: [u64; 2],
    /// One end of a channel, which belongs to the new program from then on.
    /// It sends the text there, and gets the characters that were typed.
    pub terminal: u64,
}

/// Something to wait for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Source {
    /// One of the numbers below.
    pub kind: u64,
    /// What it means depends on that.
    pub value: u64,
}

impl Source {
    /// Never ready.
    pub const NOTHING: u64 = 0;

    /// Something was typed.
    pub const KEYS: u64 = 1;

    /// The mouse is not in the state any more that the value describes.
    pub const MOUSE: u64 = 2;

    /// There is something to receive or to accept, or the other end is done. The
    /// value is a number from `CONNECT`, `LISTEN`, `OPEN_PORT`, `JOIN` and so on.
    pub const CONNECTION: u64 = 3;

    /// A program has ended. The value is its number.
    pub const PROGRAM: u64 = 4;

    /// Another question is there than the one with this `id`. Only for the `GUARD`.
    pub const QUESTION: u64 = 5;
}

/// Something that is running.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct TaskInfo {
    pub id: u64,
    /// How long it has used a processor so far, in microseconds. More than one of them
    /// at the same time counts more than once.
    pub used: u64,
    /// Its own memory in bytes. For parts of the kernel, this is zero.
    pub memory: u64,
    /// How many there are, counting the first one.
    pub threads: u32,
    /// 1 for programs, and 0 for parts of the kernel.
    pub is_program: u32,
    /// 1 if it uses a processor right now.
    pub is_running: u32,
    /// Who it works for, and 1 if it has root all the same.
    pub user: u32,
    pub has_root: u32,
    pub name_length: u32,
    pub name: [u8; 64],
}

impl TaskInfo {
    pub fn name(&self) -> &str {
        let name = self.name.get(..self.name_length as usize);
        str::from_utf8(name.unwrap_or(&[])).unwrap_or("")
    }
}

/// How a program ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Exited(u32),
    /// It did something that is not allowed.
    Crashed,
    /// Someone stopped it.
    Stopped,
}

impl Ending {
    #[allow(dead_code, reason = "only the kernel needs this")]
    pub fn to_code(self) -> u64 {
        match self {
            Self::Exited(code) => code.into(),
            Self::Crashed => 1 << 32,
            Self::Stopped => 2 << 32,
        }
    }

    #[allow(dead_code, reason = "only programs need this")]
    pub fn from_code(code: u64) -> Self {
        match code >> 32 {
            0 => Self::Exited(code as u32),
            1 => Self::Crashed,
            _ => Self::Stopped,
        }
    }
}

//! What the kernel and programs agree on. Both of them compile this file.
//!
//! A program makes a system call with the `syscall` instruction. The number of
//! the call goes in `rax`, and its arguments in `rdi`, `rsi`, `rdx` and `r10`.
//! The result comes back in `rax`, where a negative number is an `Error`. The
//! CPU overwrites `rcx` and `r11`, and all other registers stay as they are.
//!
//! A program starts at its entry point with the address of its argument in
//! `rdi`, and the length of that in `rsi`. Its stack is set up as if the entry
//! point had been called like any other function.

/// Ends the program. Takes a code, where 0 stands for success.
pub const EXIT: u64 = 0;
/// Shows text. Takes the address and length of UTF-8 text, and returns how much
/// of it was shown, which can be less than all of it.
pub const WRITE: u64 = 1;
/// Waits for a key. Takes the longest time to wait in milliseconds, or
/// `FOREVER`. Returns a character, where 8 is Backspace and 10 is Enter.
pub const READ_KEY: u64 = 2;
/// Clears the screen.
pub const CLEAR: u64 = 3;
/// Returns how long the kernel has been running, in milliseconds.
pub const UPTIME: u64 = 4;
/// Returns the time on the device's clock, in seconds since the start of 1970.
/// The device does not say which time zone that is in.
pub const TIME: u64 = 5;
/// Waits. Takes a number of milliseconds.
pub const SLEEP: u64 = 6;
/// Adds memory, filled with zeros. Takes a number of pages, and returns the
/// address of the first one. The memory is the program's until it ends.
pub const ALLOCATE: u64 = 7;
/// Starts another program. Takes the address and length of its name, then of an
/// argument to give to it. Returns a number for the new program.
pub const START: u64 = 8;
/// Waits for a program that this one started. Takes its number, and returns how
/// it ended, which `Ending` can decode. It gets the keyboard for that time.
pub const WAIT: u64 = 9;
/// Stops a program that this one started. Takes its number.
pub const STOP: u64 = 10;
/// Returns the number of blocks in the storage.
pub const STORAGE_SIZE: u64 = 11;
/// Reads one block. Takes its number, and the address to put it at.
pub const STORAGE_READ: u64 = 12;
/// Writes one block. Takes its number, and the address of the new contents.
/// They are safe from a loss of power once this returns.
pub const STORAGE_WRITE: u64 = 13;

pub const FOREVER: u64 = u64::MAX;
pub const PAGE_SIZE: usize = 4096;
/// The size of a block of storage.
pub const BLOCK_SIZE: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub enum Error {
    /// There is no system call with this number.
    UnknownCall = -1,
    /// The program may not use this memory.
    BadAddress = -2,
    BadArgument = -3,
    NotFound = -4,
    TimedOut = -5,
    OutOfMemory = -6,
    /// No disk has a partition for unoKernel.
    NoStorage = -7,
    DeviceFailed = -8,
    TooManyTasks = -9,
    /// The file is not a program that the kernel can run.
    BadProgram = -10,
    /// Someone wants this program to stop.
    Stopping = -11,
}

impl Error {
    #[allow(dead_code, reason = "only programs need this")]
    pub fn from_code(code: i64) -> Self {
        match code {
            -2 => Self::BadAddress,
            -3 => Self::BadArgument,
            -4 => Self::NotFound,
            -5 => Self::TimedOut,
            -6 => Self::OutOfMemory,
            -7 => Self::NoStorage,
            -8 => Self::DeviceFailed,
            -9 => Self::TooManyTasks,
            -10 => Self::BadProgram,
            -11 => Self::Stopping,
            _ => Self::UnknownCall,
        }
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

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
/// address of the first one. The memory is the program's until it ends, or until
/// it uses `RELEASE`.
pub const ALLOCATE: u64 = 7;
/// Starts another program. Takes the address and length of its name, then of an
/// argument to give to it. Returns a number for the new program.
pub const START: u64 = 8;
/// Waits for a program that this one started. Takes its number, and returns how
/// it ended, which `Ending` can decode. It gets the keyboard for that time.
pub const WAIT: u64 = 9;
/// Stops a program that this one started. Takes its number.
pub const STOP: u64 = 10;
// 11 to 13 were for the storage before it had files.

/// Reads a part of a file. Takes the address of a `Transfer`, and returns how
/// much there was. That is only less than asked for at the end of the file.
pub const READ_FILE: u64 = 14;
/// Writes a part of a file, which gets made if it is not there. Takes the
/// address of a `Transfer`, where the offset can be `END`. All of it is safe
/// from a loss of power once this returns, and never only some of it.
pub const WRITE_FILE: u64 = 15;
/// Like `WRITE_FILE`, but the data takes the place of everything in the file.
/// The offset must be zero.
pub const REPLACE_FILE: u64 = 16;
/// Makes a folder. Takes the address and length of its path.
pub const MAKE_FOLDER: u64 = 17;
/// Deletes a file or an empty folder. Takes the address and length of its path.
pub const REMOVE: u64 = 18;
/// Moves or renames a file or folder. Takes the address and length of its path,
/// and then of the new one.
pub const MOVE: u64 = 19;
/// Describes a file or folder. Takes the address and length of its path, and
/// the address to put a `FileInfo` at.
pub const DESCRIBE: u64 = 20;
/// Lists a folder. Takes the address and length of its path, the address to put
/// a `FileInfo` at, and a place in the folder, which starts at zero. Returns the
/// next place, or zero if there was nothing left.
pub const LIST: u64 = 21;
/// Changes the folder where paths start that do not start with a slash. Takes
/// the address and length of its path. Programs start out with the folder of
/// whoever started them.
pub const SET_FOLDER: u64 = 22;
/// Returns the length of the path of the current folder. Takes the address and
/// size of a buffer to put it in.
pub const GET_FOLDER: u64 = 23;
/// Returns how much room there is for files, in bytes. Takes 0 for all of it, or
/// 1 for the free part.
pub const SPACE: u64 = 24;
/// Plays sound after everything that this program has played before. Takes the
/// address of samples, and how many there are. Each has 16 bits for the left and
/// then the right speaker, and there are 48000 of them in a second. Returns when
/// all of them are on their way, which is a while before they can be heard.
pub const PLAY: u64 = 25;
/// Waits until the mouse does something. Takes the state that the program knows,
/// and the longest time to wait in milliseconds. Returns the new state, which
/// `Mouse` can decode.
pub const READ_MOUSE: u64 = 26;
/// Returns the width of the screen in pixels, times 65536, plus its height.
pub const SCREEN_SIZE: u64 = 27;
/// Asks another device on the network for an answer. Takes its IPv4 address as a
/// number, and the longest time to wait in milliseconds. Returns how long it
/// took, in microseconds.
pub const PING: u64 = 28;
/// Finds the IPv4 address of a name. Takes the address and length of the name.
pub const LOOK_UP: u64 = 29;
/// Returns the IPv4 address of this device, as a number.
pub const OWN_ADDRESS: u64 = 30;
/// Changes how loud sound is. Takes a number up to 100, or `FOREVER` to leave it
/// as it is. Returns the volume.
pub const VOLUME: u64 = 31;
/// Gives back pages from `ALLOCATE`. Takes the address of the first one, and how
/// many. They do not have to be all pages of one call.
pub const RELEASE: u64 = 32;
/// Takes 0 to get the size of the device's memory, or 1 to get how much of that
/// is free. Both are in bytes.
pub const MEMORY: u64 = 33;

/// Asks another device for a connection. Takes its address, a port, and the
/// longest time to wait in milliseconds. Returns a number for the connection.
pub const CONNECT: u64 = 34;
/// Lets other devices ask for connections. Takes a port, and returns a number
/// for `ACCEPT`.
pub const LISTEN: u64 = 35;
/// Waits for another device to ask. Takes the number from `LISTEN`, and the
/// longest time to wait in milliseconds, or `FOREVER`. Returns a number for the
/// connection.
pub const ACCEPT: u64 = 36;
/// Sends data over a connection. Takes the number of the connection, and the
/// address and length of the data. Returns how much of it is on its way, which
/// can be less than all of it. The rest has to be sent with another call.
pub const SEND: u64 = 37;
/// Waits for data from a connection. Takes its number, the address and length of
/// a buffer, and the longest time to wait in milliseconds, or `FOREVER`. Returns
/// how much there was, where 0 means that the other end is done.
pub const RECEIVE: u64 = 38;
/// Ends a connection, stops listening, or closes a port for messages. Takes the
/// number. Whatever was sent before still arrives. This happens by itself when a
/// program ends.
pub const CLOSE: u64 = 39;
/// Returns the address at the other end of a connection, times 65536, plus the
/// port there. Takes the number of the connection.
pub const OTHER_END: u64 = 40;
/// Opens a port for messages, which are sent with the protocol UDP. Takes the
/// port, or 0 for any. Returns a number for it, times 65536, plus the port.
pub const OPEN_PORT: u64 = 41;
/// Sends a message, which may get lost. Takes the number from `OPEN_PORT`, an
/// address and port like those from `OTHER_END`, and the address and length of up
/// to `MAX_MESSAGE` bytes.
pub const SEND_MESSAGE: u64 = 42;
/// Waits for a message. Takes the same as `RECEIVE`. Returns the length of the
/// message times 2 to the power of 48, plus where it came from, like `OTHER_END`.
pub const RECEIVE_MESSAGE: u64 = 43;

/// The most that fits into a message.
pub const MAX_MESSAGE: usize = 1472;

/// The offset where a file ends.
pub const END: u64 = u64::MAX;
/// The longest path, in bytes.
pub const MAX_PATH: usize = 256;
/// The longest name of a file or folder, in bytes.
pub const MAX_NAME: usize = 96;

/// What to read or write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Transfer {
    /// The address and length of the file's path.
    pub path: [u64; 2],
    /// Where to start in the file.
    pub offset: u64,
    /// The address and length of the data in memory.
    pub data: [u64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct FileInfo {
    /// In bytes.
    pub size: u64,
    /// When it was last changed, in seconds since the start of 1970. It is zero
    /// if the device had no clock.
    pub changed: u64,
    /// 1 for a folder, and 0 for a file.
    pub folder: u32,
    pub name_length: u32,
    pub name_bytes: [u8; MAX_NAME],
}

impl FileInfo {
    #[allow(dead_code, reason = "only programs need this")]
    pub const EMPTY: Self = Self {
        size: 0,
        changed: 0,
        folder: 0,
        name_length: 0,
        name_bytes: [0; MAX_NAME],
    };

    #[allow(dead_code, reason = "only programs need this")]
    pub fn is_folder(&self) -> bool {
        self.folder != 0
    }

    /// Only the top folder has no name.
    #[allow(dead_code, reason = "only programs need this")]
    pub fn name(&self) -> &str {
        let name = self.name_bytes.get(..self.name_length as usize);
        str::from_utf8(name.unwrap_or(&[])).unwrap_or("")
    }
}

/// What the mouse is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mouse {
    /// Where the pointer is, in pixels from the top left of the screen.
    pub x: u16,
    pub y: u16,
    /// A bit for each button that is held down: left, right, middle, and others.
    pub buttons: u8,
    /// Goes up when the wheel turns away from the person, and down when it turns
    /// back. It starts over at both ends, so only the difference matters.
    pub wheel: u8,
    /// Counts how often a button was pressed, and starts over as well.
    pub presses: u8,
}

impl Mouse {
    pub fn to_code(self) -> u64 {
        u64::from(self.x)
            | u64::from(self.y) << 16
            | u64::from(self.buttons) << 32
            | u64::from(self.wheel) << 40
            | u64::from(self.presses) << 48
    }

    #[allow(dead_code, reason = "only programs need this")]
    pub fn from_code(code: u64) -> Self {
        Self {
            x: code as u16,
            y: (code >> 16) as u16,
            buttons: (code >> 32) as u8,
            wheel: (code >> 40) as u8,
            presses: (code >> 48) as u8,
        }
    }
}

pub const FOREVER: u64 = u64::MAX;
pub const PAGE_SIZE: usize = 4096;
/// Reading and writing files is fastest in pieces of this size.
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
    /// There is no device for this.
    NoDevice = -12,
    /// The device is not connected to a network that leads there.
    NoNetwork = -13,
    AlreadyExists = -14,
    /// Something in a path is a file, but has to be a folder.
    NotAFolder = -15,
    IsAFolder = -16,
    /// Only empty folders can be deleted.
    NotEmpty = -17,
    /// There is no room for this on the disk.
    Full = -18,
    /// The path is too long or too deep, has a name that is not allowed, or
    /// cannot be used for this.
    BadName = -19,
    /// The disk has lost something that is needed for this.
    Damaged = -20,
    /// The partition has something else on it than files from unoKernel.
    NotFormatted = -21,
    /// The other device does not want this connection.
    Refused = -22,
    /// The connection does not exist any more.
    Disconnected = -23,
    /// Another program has this port.
    AlreadyInUse = -24,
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
            -12 => Self::NoDevice,
            -13 => Self::NoNetwork,
            -14 => Self::AlreadyExists,
            -15 => Self::NotAFolder,
            -16 => Self::IsAFolder,
            -17 => Self::NotEmpty,
            -18 => Self::Full,
            -19 => Self::BadName,
            -20 => Self::Damaged,
            -21 => Self::NotFormatted,
            -22 => Self::Refused,
            -23 => Self::Disconnected,
            -24 => Self::AlreadyInUse,
            _ => Self::UnknownCall,
        }
    }
}

impl Error {
    pub fn message(&self) -> &'static str {
        match self {
            Self::UnknownCall => "the kernel cannot do this",
            Self::BadAddress => "the memory does not belong to the program",
            Self::BadArgument => "this makes no sense",
            Self::NotFound => "it does not exist",
            Self::TimedOut => "there was no answer in time",
            Self::OutOfMemory => "there is not enough memory",
            Self::NoStorage => "no disk has a partition for unoKernel",
            Self::DeviceFailed => "the device reports a problem",
            Self::TooManyTasks => "too many are running",
            Self::BadProgram => "it is not a program for this kernel",
            Self::Stopping => "it was stopped",
            Self::NoDevice => "there is no device for this",
            Self::NoNetwork => "there is no network that leads there",
            Self::AlreadyExists => "it exists already",
            Self::NotAFolder => "it is not a folder",
            Self::IsAFolder => "it is a folder",
            Self::NotEmpty => "the folder is not empty",
            Self::Full => "the disk is full",
            Self::BadName => "the path cannot be used for this",
            Self::Damaged => "the disk is damaged there",
            Self::NotFormatted => "the partition has something else on it",
            Self::Refused => "the other device refuses",
            Self::Disconnected => "the connection is broken",
            Self::AlreadyInUse => "something else uses this already",
        }
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str(self.message())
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

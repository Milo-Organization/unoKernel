//! What can go wrong.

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
    /// This can only be read.
    ReadOnly = -25,
    /// This is up to root, or to whoever owns it.
    NotAllowed = -26,
    WrongPassword = -27,
    /// After some wrong passwords, the next one has to wait.
    TooManyTries = -28,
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
            -25 => Self::ReadOnly,
            -26 => Self::NotAllowed,
            -27 => Self::WrongPassword,
            -28 => Self::TooManyTries,
            _ => Self::UnknownCall,
        }
    }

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
            Self::ReadOnly => "this can only be read",
            Self::NotAllowed => "this is not allowed without root",
            Self::WrongPassword => "the password is wrong",
            Self::TooManyTries => "too many wrong passwords, wait a moment",
        }
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

//! Users, and what programs may do.

use super::MAX_PATH;

/// Not a user, but what a program works for while nobody has signed in.
pub const NOBODY: u64 = 0xFFFF;

/// What users other than the owner may do. Root may always do everything.
pub mod rights {
    /// They can read a file, or see what is in a folder.
    pub const READ: u8 = 0;
    /// Nothing at all. This also hides everything inside of a folder.
    pub const PRIVATE: u8 = 1;
    /// They can also change it. What gets made in such a folder is the same.
    pub const SHARED: u8 = 2;
}

/// What someone can take from a program, and from all that it starts. Calls for that
/// fail with `NotAllowed` then, unless it has root.
pub mod limits {
    /// Reaching other devices, and changing networks.
    pub const NETWORK: u32 = 1;
    /// Making sounds, and changing how loud they are.
    pub const SOUND: u32 = 2;
    /// Everything in `/users` and `/drives`.
    pub const FILES: u32 = 4;
    /// Asking for root.
    pub const SUDO: u32 = 8;
    pub const ALL: u32 = NETWORK | SOUND | FILES | SUDO;
}

/// What a program may not do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct LimitInfo {
    /// Some of the `limits` together.
    pub what: u32,
    pub program_length: u32,
    /// Its name if it came with the system, or else its path.
    pub program: [u8; MAX_PATH],
}

impl LimitInfo {
    #[allow(dead_code, reason = "only programs need this")]
    pub const EMPTY: Self = Self {
        what: 0,
        program_length: 0,
        program: [0; MAX_PATH],
    };

    #[allow(dead_code, reason = "only programs need this")]
    pub fn program(&self) -> &str {
        let program = self.program.get(..self.program_length as usize);
        str::from_utf8(program.unwrap_or(&[])).unwrap_or("")
    }
}

/// What `CHANGE_ACCOUNT` can do.
pub mod account {
    /// Adds a user with this name. Takes no number, and returns the new one.
    pub const ADD: u64 = 0;
    /// Only root has to keep its name. The user's folder gets the new one as well.
    pub const RENAME: u64 = 1;
    /// The text is the new password. Without one, everybody can sign in.
    pub const SET_PASSWORD: u64 = 2;
    /// The user's folder stays, but belongs to root.
    pub const REMOVE: u64 = 3;
}

/// The longest name of a user or a device, and the longest password, in bytes.
pub const MAX_ACCOUNT_NAME: usize = 32;

pub const MAX_PASSWORD: usize = 128;

/// Someone who can use the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct AccountInfo {
    /// Zero is root.
    pub number: u32,
    /// 1 if it takes a password to sign in.
    pub has_password: u32,
    pub name_length: u32,
    pub name_bytes: [u8; MAX_ACCOUNT_NAME],
}

impl AccountInfo {
    #[allow(dead_code, reason = "only programs need this")]
    pub const EMPTY: Self = Self {
        number: 0,
        has_password: 0,
        name_length: 0,
        name_bytes: [0; MAX_ACCOUNT_NAME],
    };

    #[allow(dead_code, reason = "only programs need this")]
    pub fn name(&self) -> &str {
        let name = self.name_bytes.get(..self.name_length as usize);
        str::from_utf8(name.unwrap_or(&[])).unwrap_or("")
    }
}

/// A program wants root, and someone has to decide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Question {
    pub id: u64,
    /// The program that asks.
    pub task: u64,
    /// 1 if it wants to start the program that this describes, or zero if it is
    /// that one itself.
    pub is_start: u32,
    /// 1 if a yes takes root's password.
    pub needs_password: u32,
    /// Where the program is, or only its name if it came with the system.
    pub program_length: u32,
    /// Its argument if `is_start`, or else what it says that it wants to do. Only
    /// the start, if it is long.
    pub text_length: u32,
    pub program: [u8; MAX_PATH],
    pub text: [u8; 256],
}

impl Question {
    pub const EMPTY: Self = Self {
        id: 0,
        task: 0,
        is_start: 0,
        needs_password: 0,
        program_length: 0,
        text_length: 0,
        program: [0; MAX_PATH],
        text: [0; 256],
    };

    #[allow(dead_code, reason = "only programs need this")]
    pub fn program(&self) -> &str {
        let program = self.program.get(..self.program_length as usize);
        str::from_utf8(program.unwrap_or(&[])).unwrap_or("")
    }

    #[allow(dead_code, reason = "only programs need this")]
    pub fn text(&self) -> &str {
        let text = self.text.get(..self.text_length as usize);
        str::from_utf8(text.unwrap_or(&[])).unwrap_or("")
    }
}

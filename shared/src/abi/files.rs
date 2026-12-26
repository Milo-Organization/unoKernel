//! Files and folders.

/// Reading and writing files is fastest in pieces of this size.
pub const BLOCK_SIZE: usize = 4096;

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

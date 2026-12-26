//! How unoFS looks on the disk. All numbers have the smallest byte first.
//!
//! - Blocks 0 and 1 are headers. The newer one says where the top folder is.
//! - Everything else is somewhere in the other blocks. There is no list of the
//!   free ones, because looking through all folders shows which ones are in use.
//!
//! A file with up to one block has a pointer to it. For a bigger one, that leads
//! to a block with 1024 / 2 = 512 more pointers, which lead to the contents, or
//! to more such blocks. A folder is a file with a list of entries.
//!
//! Every pointer has the checksum of what it leads to, so damage gets noticed.

use super::path::is_valid_name;
use crate::abi::{BLOCK_SIZE, MAX_NAME, rights};
use crate::users::User;
use crate::util::checksum::checksum;

pub type Block = [u8; BLOCK_SIZE];

/// How many pointers fit into a block.
pub const POINTERS: u64 = (BLOCK_SIZE / Pointer::SIZE) as u64;
/// How many blocks with pointers there can be between a file and its contents.
pub const MAX_LEVELS: u8 = 3;
/// How many entries of a folder fit into a block.
pub const ENTRIES: u64 = (BLOCK_SIZE / Entry::SIZE) as u64;
/// The blocks that have headers.
pub const HEADERS: u32 = 2;

const MAGIC: &[u8; 8] = b"unoFS\0\0\x01";

/// Where a block is, and the checksum of its contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointer {
    pub block: u32,
    pub checksum: u32,
}

impl Pointer {
    pub const SIZE: usize = 8;
    /// Leads nowhere. That part of the file is all zeros.
    pub const NONE: Self = Self {
        block: 0,
        checksum: 0,
    };

    pub fn is_none(&self) -> bool {
        self.block == 0
    }

    fn read(data: &[u8]) -> Self {
        Self {
            block: u32_at(data, 0),
            checksum: u32_at(data, 4),
        }
    }

    fn write(&self, data: &mut [u8]) {
        data[..4].copy_from_slice(&self.block.to_le_bytes());
        data[4..8].copy_from_slice(&self.checksum.to_le_bytes());
    }

    /// Reads a pointer from a block that is full of them.
    pub fn from_table(table: &Block, place: u64) -> Self {
        Self::read(&table[place as usize * Self::SIZE..])
    }

    pub fn put_in_table(&self, table: &mut Block, place: u64) {
        self.write(&mut table[place as usize * Self::SIZE..]);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
}

/// What a folder knows about something in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    pub owner: User,
    /// What others may do with it, one of `abi::rights`.
    pub rights: u8,
    /// How many blocks with pointers are on the way to the contents.
    pub levels: u8,
    pub size: u64,
    /// In seconds since the start of 1970, or zero if there was no clock.
    pub changed: u64,
    pub contents: Pointer,
    name: [u8; MAX_NAME],
    name_length: u8,
}

/// How many bytes fit into a file with this many levels.
pub fn capacity(levels: u8) -> u64 {
    POINTERS.pow(levels.into()) * BLOCK_SIZE as u64
}

impl Entry {
    pub const SIZE: usize = 128;
    const NAME_START: usize = Self::SIZE - MAX_NAME;

    /// The name has to be a valid one.
    pub const fn new(kind: Kind) -> Self {
        Self {
            kind,
            owner: User::ROOT,
            rights: 0,
            levels: 0,
            size: 0,
            changed: 0,
            contents: Pointer::NONE,
            name: [0; MAX_NAME],
            name_length: 0,
        }
    }

    pub fn with_name(mut self, name: &str) -> Self {
        assert!(is_valid_name(name));
        self.name = [0; MAX_NAME];
        self.name[..name.len()].copy_from_slice(name.as_bytes());
        self.name_length = name.len() as u8;
        self
    }

    pub fn name(&self) -> &str {
        str::from_utf8(&self.name[..usize::from(self.name_length)]).unwrap_or("")
    }

    pub fn is_folder(&self) -> bool {
        self.kind == Kind::Folder
    }

    /// May someone read the file, or look into the folder?
    pub fn can_be_seen_by(&self, user: User) -> bool {
        user == User::ROOT || user == self.owner || self.rights & rights::PRIVATE == 0
    }

    /// May someone change the file, or what is directly in the folder?
    pub fn can_be_changed_by(&self, user: User) -> bool {
        let is_shared = self.rights == rights::SHARED && user != User::NOBODY;
        user == User::ROOT || user == self.owner || is_shared
    }

    pub fn to_bytes(self) -> [u8; Self::SIZE] {
        let mut data = [0; Self::SIZE];
        data[0] = match self.kind {
            Kind::File => 1,
            Kind::Folder => 2,
        };
        data[1] = self.name_length;
        data[2] = self.levels;
        data[3] = self.rights;
        data[4..6].copy_from_slice(&self.owner.0.to_le_bytes());
        data[8..16].copy_from_slice(&self.size.to_le_bytes());
        data[16..24].copy_from_slice(&self.changed.to_le_bytes());
        self.contents.write(&mut data[24..32]);
        data[Self::NAME_START..].copy_from_slice(&self.name);
        data
    }

    /// Reads an entry, or `None` if the place is free. Fails if it makes no
    /// sense. Only the top folder may have no name.
    pub fn from_bytes(data: &[u8], is_top: bool) -> Result<Option<Self>, ()> {
        let kind = match data[0] {
            0 => return Ok(None),
            1 => Kind::File,
            2 => Kind::Folder,
            _ => return Err(()),
        };
        let mut entry = Self {
            kind,
            // Before there were users, these were zero.
            owner: User(u16::from_le_bytes([data[4], data[5]])),
            rights: data[3],
            levels: data[2],
            size: u64_at(data, 8),
            changed: u64_at(data, 16),
            contents: Pointer::read(&data[24..]),
            name: [0; MAX_NAME],
            name_length: data[1],
        };
        entry
            .name
            .copy_from_slice(&data[Self::NAME_START..Self::SIZE]);
        let has_name = entry
            .name
            .get(..usize::from(entry.name_length))
            .and_then(|name| str::from_utf8(name).ok())
            .is_some_and(is_valid_name);
        let is_fine = (has_name || is_top)
            && entry.levels <= MAX_LEVELS
            && entry.size <= capacity(entry.levels)
            && (kind == Kind::File || entry.size.is_multiple_of(Self::SIZE as u64));
        if is_fine { Ok(Some(entry)) } else { Err(()) }
    }
}

/// The start of everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    /// The one with the higher number is newer.
    pub number: u64,
    pub blocks: u32,
    pub top: Entry,
}

impl Header {
    const SIZE: usize = 32 + Entry::SIZE;

    pub fn to_block(self) -> Block {
        let mut data = [0; BLOCK_SIZE];
        data[..8].copy_from_slice(MAGIC);
        data[16..24].copy_from_slice(&self.number.to_le_bytes());
        data[24..28].copy_from_slice(&self.blocks.to_le_bytes());
        data[32..Self::SIZE].copy_from_slice(&self.top.to_bytes());
        let sum = checksum(&data);
        data[8..12].copy_from_slice(&sum.to_le_bytes());
        data
    }

    pub fn from_block(data: &Block) -> Option<Self> {
        if &data[..8] != MAGIC {
            return None;
        }
        let mut copy = *data;
        copy[8..12].fill(0); // the checksum does not cover itself
        if checksum(&copy) != u32_at(data, 8) {
            return None;
        }
        let top = Entry::from_bytes(&data[32..Self::SIZE], true).ok()??;
        top.is_folder().then_some(Self {
            number: u64_at(data, 16),
            blocks: u32_at(data, 24),
            top,
        })
    }
}

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().expect("four bytes"))
}

fn u64_at(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(data[offset..offset + 8].try_into().expect("eight bytes"))
}

pub fn self_test() {
    let mut entry = Entry::new(Kind::File).with_name("today.txt");
    (entry.levels, entry.size, entry.changed) = (1, 5000, 1_800_000_000);
    (entry.owner, entry.rights) = (User(0x102), rights::PRIVATE);
    entry.contents = Pointer {
        block: 77,
        checksum: 88,
    };
    let data = entry.to_bytes();
    assert_eq!(Entry::from_bytes(&data, false), Ok(Some(entry)));
    assert_eq!(Entry::from_bytes(&[0; 128], false), Ok(None));
    for (offset, value) in [(0, 3), (1, 0), (1, 97), (2, 0), (2, 4), (32, b'/')] {
        let mut data = data;
        data[offset] = value;
        assert_eq!(Entry::from_bytes(&data, false), Err(()), "byte {offset}");
    }

    let [root, owner, other, nobody] = [User::ROOT, entry.owner, User(1), User::NOBODY];
    for (rights, seen_by, changed_by) in [
        (0, [true; 4], [true, true, false, false]),
        (
            rights::PRIVATE,
            [true, true, false, false],
            [true, true, false, false],
        ),
        (rights::SHARED, [true; 4], [true, true, true, false]),
        // This makes no sense, so the careful one counts.
        (
            rights::PRIVATE | rights::SHARED,
            [true, true, false, false],
            [true, true, false, false],
        ),
    ] {
        entry.rights = rights;
        let users = [root, owner, other, nobody];
        assert_eq!(users.map(|user| entry.can_be_seen_by(user)), seen_by);
        assert_eq!(users.map(|user| entry.can_be_changed_by(user)), changed_by);
    }

    let header = Header {
        number: 5,
        blocks: 1000,
        top: Entry::new(Kind::Folder),
    };
    let mut block = header.to_block();
    assert_eq!(Header::from_block(&block), Some(header));
    for offset in [0, 8, 16, 24, 32, 100, BLOCK_SIZE - 1] {
        block[offset] ^= 1;
        assert_eq!(Header::from_block(&block), None, "byte {offset}");
        block[offset] ^= 1;
    }
}

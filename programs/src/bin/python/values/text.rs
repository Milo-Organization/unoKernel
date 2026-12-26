//! Text that knows how many characters it has, so finding one by its number is fast.

use alloc::boxed::Box;
use alloc::string::String;
use core::cell::Cell;

pub struct Text {
    text: Box<str>,
    count: usize,
    /// Zero until someone asks for it.
    hash: Cell<u64>,
}

impl Text {
    pub fn new(text: impl Into<Box<str>>) -> Self {
        let text = text.into();
        let count = if text.is_ascii() {
            text.len()
        } else {
            text.chars().count()
        };
        Self {
            text,
            count,
            hash: Cell::new(0),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The number of characters.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Every character is one byte.
    pub fn is_simple(&self) -> bool {
        self.count == self.text.len()
    }

    pub fn hash(&self) -> u64 {
        if self.hash.get() == 0 {
            self.hash.set(hash_bytes(self.text.as_bytes()).max(1));
        }
        self.hash.get()
    }

    /// Where a character starts, in bytes. After the last one, that is the end.
    pub fn byte_at(&self, place: usize) -> usize {
        if self.is_simple() {
            return place.min(self.text.len());
        }
        let found = self.text.char_indices().nth(place);
        found.map_or(self.text.len(), |(at, _)| at)
    }

    /// The number of the character that starts at a byte.
    pub fn place_of(&self, byte: usize) -> usize {
        if self.is_simple() {
            return byte;
        }
        self.text[..byte].chars().count()
    }

    pub fn part(&self, start: usize, end: usize) -> &str {
        if start >= end {
            return "";
        }
        let from = self.byte_at(start);
        if self.is_simple() {
            return &self.text[from..end.min(self.text.len())];
        }
        let rest = &self.text[from..];
        let length = rest.char_indices().nth(end - start);
        &rest[..length.map_or(rest.len(), |(at, _)| at)]
    }

    pub fn character(&self, place: usize) -> Option<char> {
        if self.is_simple() {
            return self.text.as_bytes().get(place).map(|&byte| byte as char);
        }
        self.text.chars().nth(place)
    }
}

pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hash = 0x51_7C_C1_B7_27_22_0A_95u64;
    for chunk in bytes.chunks(8) {
        let mut word = [0; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        hash = mix(hash, u64::from_le_bytes(word));
    }
    mix(hash, bytes.len() as u64)
}

/// Puts another number into a hash.
pub fn mix(hash: u64, more: u64) -> u64 {
    let hash = (hash.rotate_left(23) ^ more).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    hash ^ hash >> 32
}

impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl core::fmt::Debug for Text {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        self.text.fmt(formatter)
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

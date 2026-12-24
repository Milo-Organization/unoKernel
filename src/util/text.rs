//! Short pieces of text that the kernel has to keep, without allocating memory.

use core::fmt::{self, Write};

const CAPACITY: usize = 80;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Text {
    bytes: [u8; CAPACITY],
    length: usize,
}

impl Text {
    pub const EMPTY: Self = Self {
        bytes: [0; CAPACITY],
        length: 0,
    };

    /// Keeps what fits, without spaces around it. The font only has ASCII, so
    /// anything else becomes a question mark.
    pub fn new(characters: impl IntoIterator<Item = char>) -> Self {
        let mut text = Self::EMPTY;
        for character in characters {
            let byte = match character {
                ' '..='~' => character as u8,
                _ => b'?',
            };
            let is_leading_space = text.length == 0 && byte == b' ';
            if text.length < CAPACITY && !is_leading_space {
                text.bytes[text.length] = byte;
                text.length += 1;
            }
        }
        text.length = text.as_str().trim_end().len();
        text
    }

    /// Text in the 16-bit characters that UEFI uses, up to the final zero.
    pub fn from_utf16(units: impl IntoIterator<Item = u16>) -> Self {
        let units = units.into_iter().take_while(|&unit| unit != 0);
        Self::new(char::decode_utf16(units).map(|c| c.unwrap_or('?')))
    }

    pub fn as_str(&self) -> &str {
        // Only ASCII gets in, so this never fails.
        str::from_utf8(&self.bytes[..self.length]).unwrap_or("")
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }
}

impl Write for Text {
    /// Leaves out what does not fit.
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let room = CAPACITY - self.length;
        for byte in text
            .bytes()
            .filter(|b| (b' '..=b'~').contains(b))
            .take(room)
        {
            self.bytes[self.length] = byte;
            self.length += 1;
        }
        Ok(())
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_char('"')?;
        f.write_str(self.as_str())?;
        f.write_char('"')
    }
}

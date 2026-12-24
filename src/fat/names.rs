//! Names on FAT. Every file has a short one with capital letters, from the time
//! of DOS. The real one is in extra entries in front of it.

use crate::abi::MAX_NAME;

/// Eight characters, and three for the kind of file.
pub type Short = [u8; 11];

/// How many units of UTF-16 an entry for a long name has.
pub const UNITS: usize = 13;
/// The longest name that others make.
pub const MOST_UNITS: usize = 255;
/// How many entries the longest name of this kernel needs.
pub const MOST_ENTRIES: usize = MAX_NAME.div_ceil(UNITS) + 1;

const PLACES: [usize; UNITS] = [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30];

/// A name in UTF-8, cut off if it is too long.
#[derive(Clone, Copy)]
pub struct Name {
    bytes: [u8; MAX_NAME],
    length: usize,
    pub is_whole: bool,
}

impl Name {
    pub const EMPTY: Self = Self {
        bytes: [0; MAX_NAME],
        length: 0,
        is_whole: true,
    };

    pub fn new(characters: impl IntoIterator<Item = char>) -> Self {
        let mut name = Self::EMPTY;
        for character in characters {
            // These would confuse everyone who shows or uses the name.
            let is_bad = character == '/' || character.is_control();
            let character = if is_bad { '_' } else { character };
            let end = name.length + character.len_utf8();
            if end > MAX_NAME {
                name.is_whole = false;
                break;
            }
            character.encode_utf8(&mut name.bytes[name.length..end]);
            name.length = end;
        }
        name
    }

    pub fn from_units(units: &[u16]) -> Self {
        let characters = char::decode_utf16(units.iter().copied());
        Self::new(characters.map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)))
    }

    /// `case` says which half is in small letters, as Windows does it.
    pub fn from_short(short: &Short, case: u8) -> Self {
        let part = |bytes: &[u8], is_small: bool| {
            let end = bytes.iter().rposition(|&byte| byte != b' ');
            let length = end.map_or(0, |end| end + 1);
            let mut part = [' '; 8];
            for (to, &byte) in part.iter_mut().zip(&bytes[..length]) {
                *to = match byte {
                    // Every country had its own characters here.
                    0x80.. | 0x05 => '_',
                    _ if is_small => char::from(byte.to_ascii_lowercase()),
                    _ => char::from(byte),
                };
            }
            (part, length)
        };
        let (base, base_length) = part(&short[..8], case & 1 << 3 != 0);
        let (kind, kind_length) = part(&short[8..], case & 1 << 4 != 0);
        let dot = (kind_length > 0).then_some('.');
        let base = base.into_iter().take(base_length);
        Self::new(base.chain(dot).chain(kind.into_iter().take(kind_length)))
    }

    pub fn as_str(&self) -> &str {
        str::from_utf8(&self.bytes[..self.length]).unwrap_or("")
    }
}

/// Goes into every entry of a long name, to notice when a system that only knows
/// short names has changed something.
pub fn checksum(short: &Short) -> u8 {
    short
        .iter()
        .fold(0, |sum: u8, &byte| sum.rotate_right(1).wrapping_add(byte))
}

/// Reads the units of an entry for a long name.
pub fn units_of(entry: &[u8; 32]) -> [u16; UNITS] {
    PLACES.map(|at| u16::from_le_bytes([entry[at], entry[at + 1]]))
}

/// Can Windows have a file with this name on FAT?
pub fn is_allowed(name: &str) -> bool {
    !name.contains(['"', '*', ':', '<', '>', '?', '\\', '|', '/'])
        && !name.contains(char::is_control)
        && !name.ends_with(['.', ' '])
        && !name.starts_with(' ')
}

/// Turns a name into a short one, and says whether nothing got lost. Then it
/// needs no long one.
pub fn shorten(name: &str) -> (Short, bool) {
    let (base, kind) = match name.rfind('.') {
        Some(at) if at > 0 => (&name[..at], &name[at + 1..]),
        _ => (name, ""),
    };
    let mut short = *b"           ";
    let mut is_exact = true;
    let mut fill = |part: &str, start: usize, end: usize| {
        let mut at = start;
        for character in part.chars() {
            let is_fine = character.is_ascii_uppercase()
                || character.is_ascii_digit()
                || "!#$%&'()-@^_`{}~".contains(character);
            is_exact &= is_fine && at < end;
            if at == end {
                break;
            }
            let byte = match character {
                ' ' | '.' => continue,
                _ if is_fine => character as u8,
                _ if character.is_ascii_lowercase() => character.to_ascii_uppercase() as u8,
                _ => b'_',
            };
            short[at] = byte;
            at += 1;
        }
    };
    fill(base, 0, 8);
    fill(kind, 8, 11);
    if short[0] == b' ' {
        short[0] = b'_';
        is_exact = false;
    }
    (short, is_exact)
}

/// Adds a number to a short name, for when there is one like it already.
pub fn with_number(short: &Short, number: u32) -> Short {
    let mut digits = [0; 7];
    let mut rest = number;
    let mut count = 0;
    while rest > 0 && count < 6 {
        digits[count] = b'0' + (rest % 10) as u8;
        rest /= 10;
        count += 1;
    }
    let length = short[..8].iter().take_while(|&&byte| byte != b' ').count();
    let start = length.min(8 - 1 - count);
    let mut result = *short;
    result[start..8].fill(b' ');
    result[start] = b'~';
    for i in 0..count {
        result[start + 1 + i] = digits[count - 1 - i];
    }
    result
}

/// Makes a short name that is probably the only one like it.
pub fn with_check(short: &Short, name: &str, number: u32) -> Short {
    let start = number.wrapping_mul(0x9E37_79B1);
    let check = name.bytes().fold(start, |check, byte| {
        (check ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let check = check >> 16 ^ check;
    let mut result = *short;
    for (i, byte) in result[2..6].iter_mut().enumerate() {
        *byte = b"0123456789ABCDEF"[(check >> (4 * i)) as usize & 0xF];
    }
    if result[1] == b' ' {
        result[1] = b'_';
    }
    result[6..8].copy_from_slice(b"~1");
    result
}

/// The entries for a long name, in the order that they are on the disk. Returns
/// how many there are.
pub fn long_entries(name: &str, short: &Short) -> ([[u8; 32]; MOST_ENTRIES], usize) {
    const LAST: u8 = 1 << 6;
    let mut entries = [[0; 32]; MOST_ENTRIES];
    let mut units = [0xFFFF; MAX_NAME + UNITS];
    let mut length = 0;
    for unit in name.encode_utf16() {
        units[length] = unit;
        length += 1;
    }
    let count = length.div_ceil(UNITS);
    if !length.is_multiple_of(UNITS) {
        units[length] = 0;
    }
    for (i, entry) in entries[..count].iter_mut().enumerate() {
        // The end of the name comes first.
        let part = count - 1 - i;
        entry[0] = (part as u8 + 1) | if i == 0 { LAST } else { 0 };
        entry[11] = super::folder::LONG_NAME;
        entry[13] = checksum(short);
        for (at, unit) in PLACES.into_iter().zip(&units[part * UNITS..]) {
            entry[at..at + 2].copy_from_slice(&unit.to_le_bytes());
        }
    }
    (entries, count)
}

pub fn self_test() {
    let short = |name| {
        let (short, is_exact) = shorten(name);
        (str::from_utf8(&short).map(str::len), short, is_exact)
    };
    assert_eq!(short("README.TXT"), (Ok(11), *b"README  TXT", true));
    assert_eq!(short("readme.txt"), (Ok(11), *b"README  TXT", false));
    assert_eq!(short("My long name.jpeg"), (Ok(11), *b"MYLONGNAJPE", false));
    assert_eq!(short(".config"), (Ok(11), *b"CONFIG     ", false));
    assert_eq!(short("\u{E9}t\u{E9}"), (Ok(11), *b"_T_        ", false));
    assert_eq!(short("a.tar.gz").1, *b"ATAR    GZ ");
    assert_eq!(with_number(b"MYLONGNAJPE", 1), *b"MYLONG~1JPE");
    assert_eq!(with_number(b"A       TXT", 12), *b"A~12    TXT");
    assert_eq!(with_number(b"MYLONGNAJPE", 123_456), *b"M~123456JPE");
    assert_eq!(Name::from_short(b"README  TXT", 0).as_str(), "README.TXT");
    assert_eq!(
        Name::from_short(b"README  TXT", 0b11000).as_str(),
        "readme.txt"
    );
    assert_eq!(Name::from_short(b"BIN        ", 0).as_str(), "BIN");
    // An example from the specification.
    assert_eq!(checksum(b"THEQUI~1FOX"), 0x07);
    assert!(is_allowed("two words.txt") && !is_allowed("why?") && !is_allowed("end."));

    for name in ["x", "thirteen.txt1", "Sommer \u{1F31E} \u{FC}ber alles.txt"] {
        let (entries, count) = long_entries(name, b"X          ");
        let mut units = [0; MAX_NAME + UNITS];
        for (i, entry) in entries[..count].iter().rev().enumerate() {
            units[i * UNITS..][..UNITS].copy_from_slice(&units_of(entry));
        }
        let units = &units[..count * UNITS];
        let end = units.iter().position(|&unit| unit == 0);
        let units = &units[..end.unwrap_or(units.len())];
        assert_eq!(Name::from_units(units).as_str(), name);
    }
}

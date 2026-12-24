//! Reads the file with the program that the card runs. It has a header, and then
//! entries of many kinds, each with a kind and a length in front. This only
//! looks at how the file is put together, and gives the rest to the card.

/// The version that the messages in this driver are made for.
const VERSION: u32 = 77;

const START: [u8; 8] = *b"\0\0\0\0IWL\n";
const NAME: core::ops::Range<usize> = 8..72;
const VERSION_OFFSET: usize = 72;
const HEADER: usize = 88;

// Kinds of entries.
const SECTION: u32 = 19;
const RADIO: u32 = 23;

/// What a section has instead of an address if it only separates others.
const SEPARATORS: [u32; 2] = [0xFFFF_CCCC, 0xAAAA_BBBB];

/// The card has two processors, and loads more parts whenever it needs them.
pub const PARTS: usize = 3;
/// How many sections the card can have in each part.
pub const MAX_SECTIONS: usize = 64;

#[derive(Clone, Copy)]
pub struct Firmware<'a> {
    file: &'a [u8],
    /// Which kind of radio this is for.
    pub radio: u32,
}

fn number(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

/// Splits off an entry: its kind, its content, and what comes after it.
fn split_entry(data: &[u8]) -> Option<(u32, &[u8], &[u8])> {
    let (kind, length) = (number(data, 0)?, number(data, 4)? as usize);
    let (content, rest) = data.get(8..)?.split_at_checked(length)?;
    let padding = length.next_multiple_of(4) - length;
    Some((kind, content, rest.get(padding..).unwrap_or(&[])))
}

impl<'a> Firmware<'a> {
    pub fn parse(file: &'a [u8]) -> Result<Self, &'static str> {
        const DAMAGED: &str = "the file with its firmware is damaged";

        if !file.starts_with(&START) || file.len() < HEADER {
            return Err("the file with its firmware is something else");
        }
        if number(file, VERSION_OFFSET) != Some(VERSION) {
            return Err("the file with its firmware has the wrong version, it has to be 77");
        }
        let mut firmware = Self { file, radio: 0 };
        let (mut rest, mut counts, mut part) = (&file[HEADER..], [0; PARTS], 0);
        while !rest.is_empty() {
            let (kind, content, next) = split_entry(rest).ok_or(DAMAGED)?;
            rest = next;
            match kind {
                SECTION => {
                    let address = number(content, 0).ok_or(DAMAGED)?;
                    if SEPARATORS.contains(&address) {
                        part += 1;
                    } else if content.len() > 4 {
                        *counts.get_mut(part).ok_or(DAMAGED)? += 1;
                    } else {
                        return Err(DAMAGED);
                    }
                }
                RADIO => firmware.radio = number(content, 0).ok_or(DAMAGED)?,
                _ => {}
            }
        }
        let are_fine = counts
            .iter()
            .all(|count| (1..=MAX_SECTIONS).contains(count));
        if !are_fine || firmware.radio == 0 {
            return Err(DAMAGED);
        }
        Ok(firmware)
    }

    /// What Intel calls this version.
    pub fn name(&self) -> &str {
        let name = &self.file[NAME];
        let end = name.iter().position(|&byte| byte == 0);
        str::from_utf8(&name[..end.unwrap_or(name.len())]).unwrap_or("")
    }

    /// The sections, with the number of the part that each one belongs to.
    pub fn sections(&self) -> impl Iterator<Item = (usize, &'a [u8])> + use<'a> {
        let mut rest = &self.file[HEADER..];
        let mut part = 0;
        core::iter::from_fn(move || {
            loop {
                let (kind, content, next) = split_entry(rest)?;
                rest = next;
                let address = number(content, 0);
                match address {
                    Some(address) if kind == SECTION && SEPARATORS.contains(&address) => part += 1,
                    Some(_) if kind == SECTION => return Some((part, &content[4..])),
                    _ => {}
                }
            }
        })
    }
}

/// Makes a small file for tests, and returns its length. The first letters of
/// its sections say which part they are for.
pub fn example(buffer: &mut [u8; 512]) -> usize {
    let mut length = 0;
    let mut add = |data: &[u8]| {
        buffer[length..][..data.len()].copy_from_slice(data);
        length += data.len();
    };
    add(&START);
    add(b"for tests");
    add(&[0; NAME.end - NAME.start - 9]);
    add(&VERSION.to_le_bytes());
    add(&[0; HEADER - VERSION_OFFSET - 4]);
    let mut entry = |kind: u32, start: u32, content: &[u8]| {
        let length = 4 + content.len();
        add(&kind.to_le_bytes());
        add(&(length as u32).to_le_bytes());
        add(&start.to_le_bytes());
        add(content);
        add(&[0; 3][..length.next_multiple_of(4) - length]);
    };
    entry(99, 1, b"unknown");
    entry(RADIO, 0x0033_0018, &[]);
    entry(SECTION, 0, b"lfirst");
    entry(SECTION, 0x1000, b"second");
    entry(SECTION, SEPARATORS[0], &[]);
    entry(SECTION, 0x2000, b"uthird");
    entry(SECTION, SEPARATORS[1], &[]);
    entry(SECTION, 0x3000, b"vlast 12");
    length
}

pub fn self_test() {
    let mut buffer = [0; 512];
    let length = example(&mut buffer);
    let firmware = Firmware::parse(&buffer[..length]).expect("it is fine");
    assert_eq!(
        (firmware.name(), firmware.radio),
        ("for tests", 0x0033_0018)
    );
    let expected: [(usize, &[u8]); 4] = [
        (0, b"lfirst"),
        (0, b"second"),
        (1, b"uthird"),
        (2, b"vlast 12"),
    ];
    assert!(firmware.sections().eq(expected));
    for length in 0..length {
        assert!(Firmware::parse(&buffer[..length]).is_err());
    }
    buffer[VERSION_OFFSET] += 1;
    assert!(Firmware::parse(&buffer[..length]).is_err());
}

//! Reads XML files in the packed form that they have in apps.

use super::Result;
use super::bytes::{byte, part, short, size, word};
use super::pool::{POOL, Pool, chunks};
use alloc::vec::Vec;

const RESOURCE_NUMBERS: usize = 0x0180;
const START: usize = 0x0102;
const END: usize = 0x0103;
const TEXT: usize = 0x0104;
const NONE: u32 = u32::MAX;

/// The kinds of values that attributes and resources have.
pub mod kind {
    pub const NOTHING: u8 = 0x00;
    pub const RESOURCE: u8 = 0x01;
    pub const THEME: u8 = 0x02;
    pub const RESOURCE_LATER: u8 = 0x07;
    pub const THEME_LATER: u8 = 0x08;
}

pub struct Attribute {
    /// The address that stands for a group of names, as the number of a text.
    pub space: Option<u32>,
    pub name: u32,
    /// The number that Android has for the name, or zero.
    pub resource: u32,
    /// How it was written, if the file still has that.
    pub text: Option<u32>,
    pub kind: u8,
    pub data: u32,
}

pub enum Event {
    Start {
        name: u32,
        attributes: Vec<Attribute>,
    },
    End {
        name: u32,
    },
    Text(u32),
}

pub struct Document {
    pub texts: Vec<Vec<u16>>,
    /// What comes after each other, with the line that it was on.
    pub events: Vec<(u32, Event)>,
}

impl Document {
    pub fn new(data: &[u8]) -> Result<Self> {
        const NO_XML: &str = "a file in the app is no packed XML";
        const FILE: usize = 0x0003;
        if short(data, 0)? != FILE {
            return Err(NO_XML);
        }
        let mut pool = Pool::default();
        let mut resources = Vec::new();
        let mut events = Vec::new();
        for chunk in chunks(data, short(data, 2)?) {
            let chunk = chunk?;
            let body = chunk.header;
            let optional = |text: u32| (text != NONE).then_some(text);
            let event = match chunk.kind {
                POOL => {
                    pool = Pool::new(&chunk)?;
                    continue;
                }
                RESOURCE_NUMBERS => {
                    let numbers = chunk.data[body..].as_chunks::<4>().0;
                    resources.extend(numbers.iter().map(|&four| u32::from_le_bytes(four)));
                    continue;
                }
                START => {
                    let first = body + short(chunk.data, body + 8)?;
                    let each = short(chunk.data, body + 10)?.max(20);
                    let mut attributes = Vec::new();
                    for number in 0..short(chunk.data, body + 12)? {
                        let entry = part(chunk.data, first + number * each, 20)?;
                        let name = word(entry, 4)?;
                        attributes.push(Attribute {
                            space: optional(word(entry, 0)?),
                            name,
                            resource: resources.get(name as usize).copied().unwrap_or(0),
                            text: optional(word(entry, 8)?),
                            kind: byte(entry, 15)?,
                            data: word(entry, 16)?,
                        });
                    }
                    Event::Start {
                        name: word(chunk.data, body + 4)?,
                        attributes,
                    }
                }
                END => Event::End {
                    name: word(chunk.data, body + 4)?,
                },
                TEXT => Event::Text(word(chunk.data, body)?),
                _ => continue,
            };
            events.push((word(chunk.data, 8)?, event));
        }
        if pool.count() > size(data, 4)? {
            return Err(NO_XML);
        }
        let texts = (0..pool.count() as u32).map(|text| pool.units(text));
        Ok(Self {
            texts: texts.collect::<Result<_>>()?,
            events,
        })
    }
}

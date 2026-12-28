//! Finds what an app keeps outside of its code: texts, colors, sizes, styles, and
//! the names of layouts and pictures. Each has a number, and can be there more than
//! once, for different languages and screens.

use super::Result;
use super::bytes::{byte, part, short, size, word};
use super::pool::{POOL, Pool, chunk, chunks};
use super::xml::kind;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// What the app runs on, which decides between several forms of a resource.
#[derive(Clone, Copy, Debug)]
pub struct Device {
    pub language: [u8; 2],
    pub country: [u8; 2],
    /// The size of the window, in units that are a pixel at 160 dots per inch.
    pub width: u16,
    pub height: u16,
    pub density: u16,
    pub is_dark: bool,
    /// The version of Android that the app thinks it is on.
    pub version: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value {
    pub kind: u8,
    pub data: u32,
}

pub enum Entry {
    Value(Value),
    /// Several values with names: a style, a list, or the forms of a plural.
    Group {
        parent: u32,
        values: Vec<(u32, Value)>,
    },
}

/// The resources of one kind for one kind of device.
struct Form<'a> {
    data: &'a [u8],
    header: usize,
    count: usize,
    entries: usize,
    is_sparse: bool,
    has_short_offsets: bool,
    fits: Fits,
}

pub struct Table<'a> {
    texts: Pool<'a>,
    number: u32,
    name: String,
    kinds: Pool<'a>,
    keys: Pool<'a>,
    /// By the number of the kind.
    forms: BTreeMap<u8, Vec<Form<'a>>>,
}

/// For which devices something is. Zero means that it does not matter.
#[derive(Clone, Copy, Default)]
struct Fits {
    network: u32,
    language: [u8; 2],
    country: [u8; 2],
    direction: u8,
    least_side: u16,
    width: u16,
    height: u16,
    size: u8,
    is_long: u8,
    is_round: u8,
    orientation: u8,
    mode: u8,
    night: u8,
    density: u16,
    touch: u8,
    keyboard: u8,
    pixels: u32,
    version: u16,
}

impl Fits {
    fn new(data: &[u8]) -> Self {
        // Older files have shorter ones, and what is missing does not matter.
        let one = |place| byte(data, place).unwrap_or(0);
        let two = |place| short(data, place).unwrap_or(0) as u16;
        let length = size(data, 0).unwrap_or(0);
        let late = |place: usize, value: u16| if length > place { value } else { 0 };
        Self {
            network: word(data, 4).unwrap_or(0),
            language: [one(8), one(9)],
            country: [one(10), one(11)],
            orientation: one(12),
            touch: one(13),
            density: two(14),
            keyboard: one(16),
            pixels: word(data, 20).unwrap_or(0),
            version: two(24),
            size: one(28) & 0x0F,
            is_long: one(28) & 0x30,
            direction: one(28) & 0xC0,
            mode: one(29) & 0x0F,
            night: one(29) & 0x30,
            least_side: late(30, two(30)),
            width: late(32, two(32)),
            height: late(34, two(34)),
            is_round: if length > 48 { one(48) & 0x03 } else { 0 },
        }
    }

    fn is_right(&self, device: &Device) -> bool {
        const ANY_DENSITY: u16 = 0xFFFE;
        const LEFT_TO_RIGHT: u8 = 0x40;
        const NORMAL_MODE: u8 = 1;
        const FINGER: u8 = 3;
        let is_wide = device.width > device.height;
        let night = if device.is_dark { 0x20 } else { 0x10 };
        let least = device.width.min(device.height);
        let screen_size = match least {
            0..320 => 1,
            320..480 => 2,
            480..720 => 3,
            _ => 4,
        };
        let same = |wanted: u8, real: u8| wanted == 0 || wanted == real;
        self.network == 0
            && (self.language == [0; 2] || self.language == device.language)
            && (self.country == [0; 2] || self.country == device.country)
            && same(self.direction, LEFT_TO_RIGHT)
            && self.least_side <= least
            && self.width <= device.width
            && self.height <= device.height
            && self.size <= screen_size
            && self.is_long != 0x20
            && self.is_round != 2
            && same(self.orientation, if is_wide { 2 } else { 1 })
            && same(self.mode, NORMAL_MODE)
            && same(self.night, night)
            && (self.density != ANY_DENSITY || device.version >= 21)
            && same(self.touch, FINGER)
            && self.keyboard != 3
            && self.pixels == 0
            && self.version <= device.version
    }

    /// Is this a better choice than another one, if both are right? What Android
    /// looks at first comes first.
    fn is_better(&self, other: &Self, device: &Device) -> bool {
        let rank = |fits: &Self| {
            let near = match fits.density {
                0xFFFE => u32::MAX,
                density => {
                    let own = if density == 0 {
                        160
                    } else {
                        u32::from(density)
                    };
                    let wanted = u32::from(device.density);
                    // Making a picture smaller looks better than making it larger.
                    if own >= wanted {
                        100_000 - (own - wanted)
                    } else {
                        50_000 - (wanted - own)
                    }
                }
            };
            (
                (fits.language != [0; 2], fits.country != [0; 2]),
                fits.direction,
                (fits.least_side, fits.width, fits.height),
                (fits.size, fits.is_long, fits.is_round),
                (fits.orientation, fits.mode, fits.night),
                near,
                (fits.touch, fits.keyboard, fits.version),
            )
        };
        rank(self) > rank(other)
    }
}

impl<'a> Table<'a> {
    pub fn new(data: &'a [u8]) -> Result<Self> {
        const TABLE: usize = 0x0002;
        const PACKAGE: usize = 0x0200;
        let file = chunk(data, 0)?;
        if file.kind != TABLE {
            return Err("the resources of the app are damaged");
        }
        let mut table = Self {
            texts: Pool::default(),
            number: 0,
            name: String::new(),
            kinds: Pool::default(),
            keys: Pool::default(),
            forms: BTreeMap::new(),
        };
        for part in chunks(file.data, file.header) {
            let part = part?;
            match part.kind {
                POOL => table.texts = Pool::new(&part)?,
                // Apps only have one.
                PACKAGE if table.number == 0 => table.read_package(part.data, part.header)?,
                _ => {}
            }
        }
        Ok(table)
    }

    fn read_package(&mut self, data: &'a [u8], header: usize) -> Result<()> {
        const FORM: usize = 0x0201;
        self.number = word(data, 8)?;
        let name = part(data, 12, 256)?.as_chunks::<2>().0.iter();
        let name = name.map(|&two| u16::from_le_bytes(two));
        let name: Vec<u16> = name.take_while(|&unit| unit != 0).collect();
        self.name = String::from_utf16_lossy(&name);
        self.kinds = Pool::new(&chunk(data, size(data, 268)?)?)?;
        self.keys = Pool::new(&chunk(data, size(data, 276)?)?)?;
        for part in chunks(data, header) {
            let part = part?;
            if part.kind != FORM {
                continue;
            }
            let flags = byte(part.data, 9)?;
            let form = Form {
                data: part.data,
                header: part.header,
                count: size(part.data, 12)?,
                entries: size(part.data, 16)?,
                is_sparse: flags & 1 != 0,
                has_short_offsets: flags & 2 != 0,
                fits: Fits::new(part.data.get(20..).unwrap_or(&[])),
            };
            self.forms.entry(part.data[8]).or_default().push(form);
        }
        Ok(())
    }

    /// The first two digits of all numbers in this table.
    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn package(&self) -> &str {
        &self.name
    }

    pub fn units(&self, text: u32) -> Result<Vec<u16>> {
        self.texts.units(text)
    }

    /// The best form of a resource for a device, and the density that it is for.
    pub fn find(&self, resource: u32, device: &Device) -> Option<(Entry, u16)> {
        let forms = self.forms.get(&((resource >> 16) as u8))?;
        let mut best: Option<(&Form, usize)> = None;
        for form in forms.iter().filter(|form| form.fits.is_right(device)) {
            let is_better = best.is_none_or(|(best, _)| form.fits.is_better(&best.fits, device));
            if is_better && let Some(place) = form.place((resource & 0xFFFF) as usize) {
                best = Some((form, place));
            }
        }
        let (form, place) = best?;
        Some((form.entry(place).ok()?, form.fits.density))
    }

    /// The names of a resource, like "string" and "app_name".
    pub fn names(&self, resource: u32) -> Option<(String, String)> {
        let kind = (resource >> 16) as u8;
        let mut forms = self.forms.get(&kind)?.iter();
        let key = forms.find_map(|form| form.key((resource & 0xFFFF) as usize))?;
        let kind = self.kinds.text(u32::from(kind).checked_sub(1)?).ok()?;
        Some((kind, self.keys.text(key).ok()?))
    }

    /// The numbers of all resources of a kind, by their names.
    pub fn numbers_of(&self, kind: &str) -> BTreeMap<String, u32> {
        let mut all = BTreeMap::new();
        for (&number, forms) in &self.forms {
            let name = self.kinds.text(u32::from(number) - 1);
            if name.is_ok_and(|name| name == kind) {
                for form in forms {
                    for entry in 0..form.entry_count() {
                        let key = form.key(entry).and_then(|key| self.keys.text(key).ok());
                        if let Some(key) = key {
                            let place = u32::from(number) << 16 | entry as u32;
                            all.insert(key, self.number << 24 | place);
                        }
                    }
                }
            }
        }
        all
    }

    /// The other way around.
    pub fn number_of(&self, kind: &str, name: &str) -> Option<u32> {
        let mut kinds = 0..self.kinds.count() as u32;
        let kind = kinds.find(|&number| self.kinds.text(number).is_ok_and(|text| text == kind))?;
        let mut keys = 0..self.keys.count() as u32;
        let key = keys.find(|&number| self.keys.text(number).is_ok_and(|text| text == name))?;
        let forms = self.forms.get(&(kind as u8 + 1))?;
        let entry = forms.iter().find_map(|form| {
            let mut entries = 0..form.entry_count();
            entries.find(|&entry| form.key(entry) == Some(key))
        })?;
        Some(self.number << 24 | (kind + 1) << 16 | entry as u32)
    }
}

impl Form<'_> {
    /// One more than the highest number that an entry can have.
    fn entry_count(&self) -> usize {
        if self.is_sparse {
            let last = self.header + self.count.saturating_sub(1) * 4;
            short(self.data, last).map_or(0, |last| last + 1)
        } else {
            self.count
        }
    }

    /// Where an entry is, if this form has it.
    fn place(&self, number: usize) -> Option<usize> {
        let offset = if self.is_sparse {
            let entry = |place| self.header + place * 4;
            let mut places = 0..self.count;
            let place = places.find(|&place| short(self.data, entry(place)) == Ok(number))?;
            short(self.data, entry(place) + 2).ok()? * 4
        } else if number >= self.count {
            return None;
        } else if self.has_short_offsets {
            let offset = short(self.data, self.header + number * 2).ok()?;
            (offset != 0xFFFF).then_some(offset * 4)?
        } else {
            let offset = word(self.data, self.header + number * 4).ok()?;
            (offset != u32::MAX).then_some(offset as usize)?
        };
        Some(self.entries + offset)
    }

    fn key(&self, number: usize) -> Option<u32> {
        const COMPACT: usize = 8;
        let place = self.place(number)?;
        if short(self.data, place + 2).ok()? & COMPACT != 0 {
            return Some(short(self.data, place).ok()? as u32);
        }
        word(self.data, place + 4).ok()
    }

    fn entry(&self, place: usize) -> Result<Entry> {
        const GROUP: usize = 1;
        const COMPACT: usize = 8;
        let value = |place: usize| -> Result<Value> {
            Ok(Value {
                kind: byte(self.data, place + 3)?,
                data: word(self.data, place + 4)?,
            })
        };
        let (length, flags) = (short(self.data, place)?, short(self.data, place + 2)?);
        if flags & COMPACT != 0 {
            return Ok(Entry::Value(Value {
                kind: (flags >> 8) as u8,
                data: word(self.data, place + 4)?,
            }));
        }
        if flags & GROUP == 0 {
            return value(place + length).map(Entry::Value);
        }
        let (parent, count) = (word(self.data, place + 8)?, size(self.data, place + 12)?);
        let mut values = Vec::new();
        for number in 0..count {
            let entry = place + length + number * 12;
            values.push((word(self.data, entry)?, value(entry + 4)?));
        }
        Ok(Entry::Group { parent, values })
    }
}

/// Does a value only name another resource?
pub fn is_reference(value: Value) -> bool {
    matches!(value.kind, kind::RESOURCE | kind::RESOURCE_LATER)
}

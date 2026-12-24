//! Input devices that describe what their reports look like. USB and I2C both
//! have them, and only the way to get a report is different.

pub mod mouse;
pub mod touchpad;

/// Where a value is in a report, and what it can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// In bits, from the start of the report.
    offset: usize,
    size: usize,
    low: i32,
    high: i32,
    /// It is a change instead of a position.
    is_relative: bool,
    /// How far it is from the lowest value to the highest, in thousandths of a
    /// millimeter. Zero if the device does not say that.
    length: u32,
}

impl Field {
    fn read(&self, report: &[u8]) -> Option<i32> {
        let value = read_bits(report, self.offset, self.size)?;
        let unused = 32 - self.size as u32;
        Some(if self.low < 0 {
            (value << unused) as i32 >> unused
        } else {
            i32::try_from(value).unwrap_or(i32::MAX)
        })
    }

    /// Reads a position, and stretches it to a range that starts at zero.
    fn read_position(&self, report: &[u8], end: u32) -> Option<u32> {
        let value = self.read(report)?.clamp(self.low, self.high.max(self.low));
        let range = i64::from(self.high) - i64::from(self.low);
        let position = (i64::from(value) - i64::from(self.low)) * i64::from(end) / range.max(1);
        u32::try_from(position).ok()
    }
}

/// Reads up to 32 bits.
fn read_bits(report: &[u8], offset: usize, size: usize) -> Option<u32> {
    let mut value = 0;
    for i in 0..size {
        let bit = offset + i;
        value |= u32::from(report.get(bit / 8)? >> (bit % 8) & 1) << i;
    }
    Some(value)
}

/// What a field is for: the page of a big table, and the number on it.
type Usage = u32;
/// These bits have no meaning.
const NOTHING: Usage = 0;
const POINTER: Usage = 0x1_0001;
const MOUSE: Usage = 0x1_0002;
const X: Usage = 0x1_0030;
const Y: Usage = 0x1_0031;
const WHEEL: Usage = 0x1_0038;
const FIRST_BUTTON: Usage = 0x9_0001;
const TOUCHPAD: Usage = 0xD_0005;
const FINGER: Usage = 0xD_0022;
const TIP: Usage = 0xD_0042;
const CONFIDENCE: Usage = 0xD_0047;
const CONTACT: Usage = 0xD_0051;
const MODE: Usage = 0xD_0052;
const CONTACT_COUNT: Usage = 0xD_0054;
const SURFACE_SWITCH: Usage = 0xD_0057;
const BUTTON_SWITCH: Usage = 0xD_0058;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    /// The device sends these.
    Input,
    /// The kernel sends these.
    Output,
    /// Settings that the kernel can read and change.
    Setting,
}

const MOST_GROUPS: usize = 8;

/// The groups that a field is in, the largest first.
#[derive(Clone, Copy, Default)]
struct Groups {
    usages: [Usage; MOST_GROUPS],
    count: usize,
    /// How many groups for fingers there were until now.
    fingers: usize,
}

impl Groups {
    fn contains(&self, usage: Usage) -> bool {
        self.usages[..self.count.min(MOST_GROUPS)].contains(&usage)
    }

    fn enter(&mut self, usage: Usage) {
        if let Some(place) = self.usages.get_mut(self.count) {
            *place = usage;
        }
        self.count += 1;
        self.fingers += usize::from(usage == FINGER);
    }

    fn leave(&mut self) -> Option<()> {
        self.count = self.count.checked_sub(1)?;
        Some(())
    }
}

/// A field that a device has described.
struct Found<'a> {
    direction: Direction,
    /// The first byte of the reports that it is in, if there are several kinds.
    kind: Option<u8>,
    usage: Usage,
    field: Field,
    /// How many fields for the same thing come from here on.
    left: usize,
    groups: &'a Groups,
}

/// Settings that stay until they are changed.
#[derive(Clone, Copy, Default)]
struct Settings {
    page: u32,
    low: i32,
    high: i32,
    real_low: i32,
    real_high: i32,
    unit: u32,
    exponent: u32,
    size: usize,
    count: usize,
    kind: Option<u8>,
}

impl Settings {
    /// The real size of the whole range, in thousandths of a millimeter.
    fn length(&self) -> u32 {
        // The lowest four bits say which system it is, the next ones that it is
        // a length and nothing else.
        let unit = match self.unit {
            0x11 => 10_000,
            0x13 => 25_400,
            _ => return 0,
        };
        let range = i64::from(self.real_high) - i64::from(self.real_low);
        let power = 10i64.pow(match self.exponent & 0xF {
            exponent @ 0..8 => exponent,
            exponent => 16 - exponent,
        });
        let length = range.checked_mul(unit).and_then(|length| {
            if self.exponent & 0xF < 8 {
                length.checked_mul(power)
            } else {
                Some(length / power)
            }
        });
        // Nothing is longer than this, and it keeps the numbers small.
        const LONGEST: u32 = 2_000_000;
        let length = length.and_then(|length| u32::try_from(length).ok());
        length.filter(|&length| length <= LONGEST).unwrap_or(0)
    }
}

/// Goes through the description of a device's reports, and hands out each field.
/// Returns nothing if the description makes no sense.
fn read_description(description: &[u8], mut on_field: impl FnMut(Found)) -> Option<()> {
    let mut settings = Settings::default();
    let mut saved = [Settings::default(); 4];
    let mut saved_count = 0;
    // What the next field is for: a list, or a range.
    let mut usages = [NOTHING; 16];
    let mut usage_count = 0;
    let mut first_usage = None;
    // Where the next field goes in each kind of report.
    let mut ends = [(Direction::Input, None, 0); 32];
    let mut groups = Groups::default();

    let mut rest = description;
    while let [prefix, tail @ ..] = rest {
        const LONG: u8 = 0xFE;
        if *prefix == LONG {
            let length = usize::from(*tail.first()?);
            rest = tail.get(length + 2..)?;
            continue;
        }
        let length = [0, 1, 2, 4][usize::from(prefix & 0b11)];
        let (data, tail) = tail.split_at_checked(length)?;
        rest = tail;
        let mut bytes = [0; 4];
        bytes[..length].copy_from_slice(data);
        let value = u32::from_le_bytes(bytes);
        let signed = match length {
            1 => i32::from(value as i8),
            2 => i32::from(value as i16),
            _ => value as i32,
        };
        // Some forget that the highest value has a sign if the lowest one does.
        let high = |low: i32| {
            if low >= 0 {
                value.min(i32::MAX as u32) as i32
            } else {
                signed
            }
        };
        let usage = if length == 4 {
            value
        } else {
            settings.page << 16 | value
        };

        match prefix & !0b11 {
            0x04 => settings.page = value & 0xFFFF,
            0x14 => settings.low = signed,
            0x24 => settings.high = high(settings.low),
            0x34 => settings.real_low = signed,
            0x44 => settings.real_high = high(settings.real_low),
            0x54 => settings.exponent = value,
            0x64 => settings.unit = value,
            0x74 => settings.size = value as usize,
            0x84 => settings.kind = Some(value as u8),
            0x94 => settings.count = value as usize,
            0xA4 => {
                *saved.get_mut(saved_count)? = settings;
                saved_count += 1;
            }
            0xB4 => {
                saved_count = saved_count.checked_sub(1)?;
                settings = saved[saved_count];
            }
            0x08 => {
                if let Some(place) = usages.get_mut(usage_count) {
                    *place = usage;
                    usage_count += 1;
                }
            }
            0x18 => first_usage = Some(usage),
            0xA0 => groups.enter(if usage_count > 0 { usages[0] } else { NOTHING }),
            0xC0 => groups.leave()?,
            item @ (0x80 | 0x90 | 0xB0) => {
                const CONSTANT: u32 = 1 << 0;
                const VARIABLE: u32 = 1 << 1;
                const RELATIVE: u32 = 1 << 2;

                let direction = match item {
                    0x80 => Direction::Input,
                    0x90 => Direction::Output,
                    _ => Direction::Setting,
                };
                let Settings {
                    kind, size, count, ..
                } = settings;
                if size > 1024 || count > 1024 {
                    return None;
                }
                let place = ends
                    .iter()
                    .position(|&(d, k, end)| d == direction && k == kind && end > 0)
                    .or_else(|| ends.iter().position(|&(_, _, end)| end == 0))?;
                let first = match (ends[place], kind) {
                    ((_, _, 0), Some(_)) => 8,
                    ((_, _, end), _) => end,
                };
                ends[place] = (direction, kind, first + size * count);

                let mut found = Found {
                    direction,
                    kind,
                    usage: NOTHING,
                    field: Field {
                        offset: first,
                        size: size * count,
                        low: settings.low,
                        high: settings.high,
                        is_relative: value & RELATIVE != 0,
                        length: settings.length(),
                    },
                    left: 1,
                    groups: &groups,
                };
                let is_value = value & (CONSTANT | VARIABLE) == VARIABLE;
                let has_usage = first_usage.is_some() || usage_count > 0;
                if !is_value || !has_usage || !(1..=32).contains(&size) {
                    on_field(found);
                } else {
                    for i in 0..count {
                        found.usage = match first_usage {
                            Some(first) => first.saturating_add(i as u32),
                            None => usages[i.min(usage_count - 1)],
                        };
                        (found.field.offset, found.field.size) = (first + i * size, size);
                        found.left = count - i;
                        on_field(Found { ..found });
                    }
                }
            }
            _ => {}
        }
        // These only count for one group or field.
        if matches!(prefix & 0b1100, 0) {
            usage_count = 0;
            first_usage = None;
        }
    }
    Some(())
}

pub fn self_test() {
    let length = |unit, exponent, real_high| {
        let settings = Settings {
            unit,
            exponent,
            real_high,
            ..Settings::default()
        };
        settings.length()
    };
    // 10.5 centimeters, 4 inches, no unit, and nonsense.
    assert_eq!(length(0x11, 0x0E, 1050), 105_000);
    assert_eq!(length(0x13, 0, 4), 101_600);
    assert_eq!(length(0, 0, 4), 0);
    assert_eq!(length(0x11, 7, i32::MAX), 0);
    assert_eq!(length(0x11, 0, -4), 0);

    mouse::self_test();
    touchpad::self_test();
}

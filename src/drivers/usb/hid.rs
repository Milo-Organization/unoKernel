//! Input devices other than keyboards. Each one describes what its reports look
//! like, so this works with nearly everything that points at things.

use super::description::Interface;
use crate::input::mouse::{self, Motion};

/// Says how long the description of the reports is.
const DETAILS: u8 = 0x21;

pub fn description_size(interface: &Interface) -> Option<usize> {
    let details = interface.details(DETAILS).next()?;
    let size = u16::from_le_bytes([*details.get(7)?, *details.get(8)?]);
    Some(size.into())
}

/// Where a value is in a report, and what it can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Field {
    /// In bits, from the start of the report.
    offset: usize,
    size: usize,
    low: i32,
    high: i32,
    /// It is a change instead of a position.
    is_relative: bool,
}

/// Where the interesting parts of a mouse's reports are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// The first byte of the right reports, if there are several kinds.
    kind: Option<u8>,
    x: Field,
    y: Field,
    wheel: Option<Field>,
    /// The first button, and how many there are.
    buttons: Option<(usize, usize)>,
}

impl Field {
    const fn change(offset: usize) -> Self {
        Self {
            offset,
            size: 8,
            low: -127,
            high: 127,
            is_relative: true,
        }
    }

    fn read(&self, report: &[u8]) -> Option<i32> {
        let value = read_bits(report, self.offset, self.size)?;
        let unused = 32 - self.size as u32;
        Some(if self.low < 0 {
            (value << unused) as i32 >> unused
        } else {
            i32::try_from(value).unwrap_or(i32::MAX)
        })
    }

    /// Reads a position, and stretches it to 16 bits.
    fn read_position(&self, report: &[u8]) -> Option<u16> {
        let value = self.read(report)?.clamp(self.low, self.high);
        let range = i64::from(self.high) - i64::from(self.low);
        let position = (i64::from(value) - i64::from(self.low)) * 0xFFFF / range.max(1);
        u16::try_from(position).ok()
    }
}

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
const POINTER: Usage = 0x1_0001;
const MOUSE: Usage = 0x1_0002;
const X: Usage = 0x1_0030;
const Y: Usage = 0x1_0031;
const WHEEL: Usage = 0x1_0038;
const FIRST_BUTTON: Usage = 0x9_0001;

/// Settings that stay until they are changed.
#[derive(Clone, Copy, Default)]
struct Settings {
    page: u32,
    low: i32,
    high: i32,
    size: usize,
    count: usize,
    kind: Option<u8>,
}

/// A field that could belong to a mouse, and the kind of report it is in.
type Found = Option<(Option<u8>, Field)>;

impl Layout {
    /// What every mouse can do for the sake of old firmware.
    pub const SIMPLE_MOUSE: Self = Self {
        kind: None,
        x: Field::change(8),
        y: Field::change(16),
        wheel: None,
        buttons: Some((0, 3)),
    };

    /// Reads the description of a device's reports. Returns nothing if it does
    /// not point at anything.
    pub fn new(description: &[u8]) -> Option<Self> {
        let mut settings = Settings::default();
        let mut saved = [Settings::default(); 4];
        let mut saved_count = 0;
        // What the next field is for: a list, or a range.
        let mut usages = [0; 16];
        let mut usage_count = 0;
        let mut first_usage = None;
        // Where the next field goes in each kind of report.
        let mut ends = [(None, 0); 16];
        let mut depth = 0u32;
        let mut mouse_depth = None;
        let (mut x, mut y, mut wheel): (Found, Found, Found) = (None, None, None);
        let mut buttons = None;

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
            let usage = if length == 4 {
                value
            } else {
                settings.page << 16 | value
            };

            match prefix & !0b11 {
                0x04 => settings.page = value & 0xFFFF,
                0x14 => settings.low = signed,
                // Some forget that this one has a sign as well.
                0x24 if settings.low >= 0 => settings.high = value.min(i32::MAX as u32) as i32,
                0x24 => settings.high = signed,
                0x74 => settings.size = value as usize,
                0x84 => {
                    settings.kind = Some(value as u8);
                }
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
                // A group of fields.
                0xA0 => {
                    let is_mouse = matches!(usages[0], POINTER | MOUSE) && usage_count > 0;
                    if is_mouse && mouse_depth.is_none() {
                        mouse_depth = Some(depth);
                    }
                    depth += 1;
                }
                0xC0 => {
                    depth = depth.checked_sub(1)?;
                    mouse_depth = mouse_depth.filter(|&mouse| mouse < depth);
                }
                // Fields for input.
                0x80 => {
                    const CONSTANT: u32 = 1 << 0;
                    const VARIABLE: u32 = 1 << 1;
                    const RELATIVE: u32 = 1 << 2;

                    let Settings {
                        kind, size, count, ..
                    } = settings;
                    if size > 1024 || count > 1024 {
                        return None;
                    }
                    let place = ends
                        .iter()
                        .position(|&(other, end)| other == kind && end > 0)
                        .or_else(|| ends.iter().position(|&(_, end)| end == 0))?;
                    let first = match (ends[place], kind) {
                        ((_, 0), Some(_)) => 8,
                        ((_, end), _) => end,
                    };
                    ends[place] = (kind, first + size * count);

                    let is_value = value & (CONSTANT | VARIABLE) == VARIABLE;
                    let is_wanted = is_value && mouse_depth.is_some() && (1..=32).contains(&size);
                    for i in (0..count).filter(|_| is_wanted) {
                        let usage = match first_usage {
                            Some(first) => first + i as u32,
                            None if usage_count == 0 => break,
                            None => usages[i.min(usage_count - 1)],
                        };
                        let field = Field {
                            offset: first + i * size,
                            size,
                            low: settings.low,
                            high: settings.high,
                            is_relative: value & RELATIVE != 0,
                        };
                        match usage {
                            X => x = x.or(Some((kind, field))),
                            Y => y = y.or(Some((kind, field))),
                            WHEEL => wheel = wheel.or(Some((kind, field))),
                            FIRST_BUTTON if size == 1 && buttons.is_none() => {
                                buttons = Some((kind, field.offset, (count - i).min(8)));
                            }
                            _ => {}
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

        let ((kind, x), (y_kind, y)) = (x?, y?);
        if y_kind != kind || x.is_relative != y.is_relative {
            return None;
        }
        Some(Self {
            kind,
            x,
            y,
            wheel: wheel.filter(|found| found.0 == kind).map(|found| found.1),
            buttons: buttons
                .filter(|found| found.0 == kind)
                .map(|(_, offset, count)| (offset, count)),
        })
    }

    /// Returns how the mouse moved, how far its wheel turned, and its buttons.
    fn read(&self, report: &[u8]) -> Option<(Motion, i32, u8)> {
        if self.kind.is_some() && self.kind != report.first().copied() {
            return None;
        }
        let motion = if self.x.is_relative {
            Motion::By(self.x.read(report)?, self.y.read(report)?)
        } else {
            Motion::To(self.x.read_position(report)?, self.y.read_position(report)?)
        };
        let wheel = self.wheel.and_then(|wheel| wheel.read(report)).unwrap_or(0);
        let buttons = self
            .buttons
            .and_then(|(offset, count)| read_bits(report, offset, count))
            .unwrap_or(0);
        Some((motion, wheel, buttons as u8))
    }

    pub fn handle(&self, report: &[u8]) {
        if let Some((motion, wheel, buttons)) = self.read(report) {
            mouse::handle(motion, wheel, buttons);
        }
    }
}

pub fn self_test() {
    // Three buttons, X, Y and a wheel with 8 bits each.
    let simple = [
        0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x09, 0x01, 0xA1, 0x00, 0x05, 0x09, 0x19, 0x01, 0x29,
        0x03, 0x15, 0x00, 0x25, 0x01, 0x95, 0x03, 0x75, 0x01, 0x81, 0x02, 0x95, 0x01, 0x75, 0x05,
        0x81, 0x01, 0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x09, 0x38, 0x15, 0x81, 0x25, 0x7F, 0x75,
        0x08, 0x95, 0x03, 0x81, 0x06, 0xC0, 0xC0,
    ];
    let layout = Layout::new(&simple).expect("this is a mouse");
    assert_eq!(
        layout.read(&[0b101, 5, 0xFE, 0xFF]),
        Some((Motion::By(5, -2), -1, 0b101))
    );
    assert_eq!(layout.read(&[0, 5, 1]), Some((Motion::By(5, 1), 0, 0)));
    assert_eq!(layout.read(&[0, 5]), None);
    let expected = Layout {
        wheel: Some(Field::change(24)),
        ..Layout::SIMPLE_MOUSE
    };
    assert_eq!(layout, expected);

    // A wireless receiver: a keyboard first, then a mouse with 12-bit numbers.
    let receiver = [
        0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x85, 0x01, 0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x15,
        0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0xC0, //
        0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x85, 0x02, 0x09, 0x01, 0xA1, 0x00, 0x05, 0x09, 0x19,
        0x01, 0x29, 0x10, 0x15, 0x00, 0x25, 0x01, 0x95, 0x10, 0x75, 0x01, 0x81, 0x02, 0x05, 0x01,
        0x16, 0x01, 0xF8, 0x26, 0xFF, 0x07, 0x75, 0x0C, 0x95, 0x02, 0x09, 0x30, 0x09, 0x31, 0x81,
        0x06, 0x15, 0x81, 0x25, 0x7F, 0x75, 0x08, 0x95, 0x01, 0x09, 0x38, 0x81, 0x06, 0xC0, 0xC0,
    ];
    let layout = Layout::new(&receiver).expect("this has a mouse");
    // X is 0x123, and Y is -2.
    let report = [2, 1, 0, 0x23, 0xE1, 0xFF, 1];
    assert_eq!(layout.read(&report), Some((Motion::By(0x123, -2), 1, 1)));
    assert_eq!(layout.read(&[1, 1, 0, 0x23, 0xE1, 0xFF, 1]), None);
    assert_eq!(Layout::new(&receiver[..24]), None, "just a keyboard");

    // A tablet, which reports positions from 0 to 0x7FFF.
    let tablet = [
        0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x09, 0x01, 0xA1, 0x00, 0x05, 0x01, 0x09, 0x30, 0x09,
        0x31, 0x15, 0x00, 0x26, 0xFF, 0x7F, 0x75, 0x10, 0x95, 0x02, 0x81, 0x02, 0xC0, 0xC0,
    ];
    let layout = Layout::new(&tablet).expect("this points at things");
    assert_eq!(
        layout.read(&[0xFF, 0x7F, 0, 0]),
        Some((Motion::To(0xFFFF, 0), 0, 0))
    );

    for description in [&simple[..], &receiver, &tablet] {
        let mut damaged = [0; 128];
        let damaged = &mut damaged[..description.len()];
        for offset in 0..description.len() {
            for value in [0, 0x7F, 0xFE, 0xFF] {
                damaged.copy_from_slice(description);
                damaged[offset] = value;
                if let Some(layout) = Layout::new(damaged) {
                    let _ = layout.read(&[0xFF; 8]);
                }
            }
            let _ = Layout::new(&description[..offset]);
        }
    }
}

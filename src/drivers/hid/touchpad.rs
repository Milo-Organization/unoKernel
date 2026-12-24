//! Touchpads that tell where each finger is, instead of pretending to be a mouse.
//! Nearly every laptop since about 2015 has one of these.

use super::{
    BUTTON_SWITCH, CONFIDENCE, CONTACT, CONTACT_COUNT, Direction, FINGER, FIRST_BUTTON, Field,
    Found, MODE, SURFACE_SWITCH, TIP, TOUCHPAD, X, Y, read_description,
};
use crate::input::touchpad::{Contact, MOST_FINGERS};

/// Where the parts for one finger are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Finger {
    tip: Option<Field>,
    /// Not set for a palm.
    confidence: Option<Field>,
    id: Option<Field>,
    x: Option<Field>,
    y: Option<Field>,
}

/// Something that the kernel can change, in a report of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Setting {
    kind: u8,
    offset: usize,
    size: usize,
}

const MOST_SETTINGS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    kind: Option<u8>,
    fingers: [Finger; MOST_FINGERS],
    count: Option<Field>,
    button: Option<Field>,
    mode: Setting,
    /// Lets it report fingers, and the button.
    switches: [Option<Setting>; 2],
}

/// What one report says. Some touchpads need several for all fingers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub contacts: [Option<Contact>; MOST_FINGERS],
    /// How many contacts there are in this report and the next ones. Zero if this
    /// belongs to the one before.
    pub count: usize,
    pub button: bool,
}

/// The largest report that changes a setting.
pub const SETTING_CAPACITY: usize = 64;

impl Layout {
    /// Returns nothing if this is not a touchpad of this kind.
    pub fn new(description: &[u8]) -> Option<Self> {
        let mut kind = None;
        let mut fingers = [Finger::default(); MOST_FINGERS];
        let (mut count, mut button) = (None, None);
        let (mut mode, mut switches) = (None, [None; 2]);
        read_description(description, |found: Found| {
            let setting = || {
                Some(Setting {
                    kind: found.kind?,
                    offset: found.field.offset,
                    size: found.field.size,
                })
            };
            if found.direction == Direction::Setting {
                match found.usage {
                    MODE => mode = mode.or_else(setting),
                    SURFACE_SWITCH => switches[0] = switches[0].or_else(setting),
                    BUTTON_SWITCH => switches[1] = switches[1].or_else(setting),
                    _ => {}
                }
                return;
            }
            if found.direction != Direction::Input || !found.groups.contains(TOUCHPAD) {
                return;
            }
            if found.groups.contains(FINGER) {
                // The first finger says which reports are the right ones.
                let right = *kind.get_or_insert(found.kind);
                let place = found.groups.fingers - 1;
                if let Some(finger) = fingers.get_mut(place).filter(|_| right == found.kind) {
                    let place = match found.usage {
                        TIP => &mut finger.tip,
                        CONFIDENCE => &mut finger.confidence,
                        CONTACT => &mut finger.id,
                        X => &mut finger.x,
                        Y => &mut finger.y,
                        _ => return,
                    };
                    *place = place.or(Some(found.field));
                }
            } else if found.usage == CONTACT_COUNT {
                count = count.or(Some((found.kind, found.field)));
            } else if found.usage == FIRST_BUTTON {
                button = button.or(Some((found.kind, found.field)));
            }
        })?;
        let kind = kind?;
        let first = fingers[0];
        (first.tip.is_some() && first.x.is_some() && first.y.is_some()).then_some(())?;
        let in_report = |found: Option<(Option<u8>, Field)>| {
            found.filter(|found| found.0 == kind).map(|found| found.1)
        };
        Some(Self {
            kind,
            fingers,
            count: in_report(count),
            button: in_report(button),
            mode: mode?,
            switches,
        })
    }

    pub fn read(&self, report: &[u8]) -> Option<Report> {
        if self.kind.is_some() && self.kind != report.first().copied() {
            return None;
        }
        let is_set = |field: Option<Field>| Some(field?.read(report)? != 0);
        // How large they are if they do not say so.
        const WIDTH: u32 = 100_000;
        const HEIGHT: u32 = 60_000;
        let position = |field: Option<Field>, usual: u32| {
            let field = field?;
            let length = if field.length == 0 {
                usual
            } else {
                field.length
            };
            Some(field.read_position(report, length)? as i32)
        };
        let mut result = Report {
            button: is_set(self.button).unwrap_or(false),
            ..Report::default()
        };
        for (place, finger) in self.fingers.iter().enumerate() {
            let (Some(is_down), Some(x), Some(y)) = (
                is_set(finger.tip),
                position(finger.x, WIDTH),
                position(finger.y, HEIGHT),
            ) else {
                continue;
            };
            let id = finger.id.and_then(|id| id.read(report));
            result.contacts[place] = Some(Contact {
                id: id.unwrap_or(place as i32),
                x,
                y,
                is_down,
                is_finger: is_set(finger.confidence).unwrap_or(true),
            });
        }
        result.count = match self.count {
            Some(count) => count.read(report)?.clamp(0, 64) as usize,
            None => result.contacts.iter().flatten().count(),
        };
        Some(result)
    }

    /// How large the area for fingers is, in thousandths of a millimeter.
    pub fn size(&self) -> (i32, i32) {
        let length = |field: Option<Field>, usual| match field.map(|field| field.length) {
            None | Some(0) => usual,
            Some(length) => length as i32,
        };
        let Finger { x, y, .. } = self.fingers[0];
        (length(x, 100_000), length(y, 60_000))
    }

    /// The reports to send at the start. Until then, a touchpad pretends to be a
    /// mouse. Each comes with
    /// its kind, and its length in the array.
    pub fn first_settings(&self) -> impl Iterator<Item = (u8, [u8; SETTING_CAPACITY], usize)> {
        const FINGERS: u32 = 3;
        const ON: u32 = 1;

        let settings = [
            Some((self.mode, FINGERS)),
            self.switches[0].map(|setting| (setting, ON)),
            self.switches[1].map(|setting| (setting, ON)),
        ];
        let mut kinds = [None; MOST_SETTINGS];
        for (place, setting) in kinds.iter_mut().zip(settings) {
            *place = setting.map(|(setting, _)| setting.kind);
        }
        (0..MOST_SETTINGS).filter_map(move |place| {
            let kind = kinds[place]?;
            // Several of them can share a report, which then goes out once.
            if kinds[..place].contains(&Some(kind)) {
                return None;
            }
            let mut report = [0; SETTING_CAPACITY];
            let mut end = 8;
            report[0] = kind;
            for (setting, value) in settings.into_iter().flatten() {
                if setting.kind == kind {
                    write_bits(&mut report, setting.offset, setting.size, value);
                    end = end.max(setting.offset + setting.size);
                }
            }
            Some((kind, report, end.div_ceil(8).min(SETTING_CAPACITY)))
        })
    }
}

fn write_bits(report: &mut [u8], offset: usize, size: usize, value: u32) {
    for i in 0..size {
        let bit = offset + i;
        if let Some(byte) = report.get_mut(bit / 8) {
            *byte |= ((value >> i & 1) as u8) << (bit % 8);
        }
    }
}

/// What the simulated touchpad says about itself: two fingers with 12 bits for
/// each direction, on 102.4 by 51.2 millimeters, and a mouse in front of it for
/// old systems.
pub const EXAMPLE: &[u8] = &[
    0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x85, 0x02, 0x09, 0x01, 0xA1, 0x00, 0x05, 0x09, 0x19, 0x01,
    0x29, 0x02, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x02, 0x81, 0x02, 0x95, 0x06, 0x81, 0x01,
    0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x15, 0x81, 0x25, 0x7F, 0x75, 0x08, 0x95, 0x02, 0x81, 0x06,
    0xC0, 0xC0, //
    // The touchpad, with the first finger.
    0x05, 0x0D, 0x09, 0x05, 0xA1, 0x01, 0x85, 0x03, //
    0x09, 0x22, 0xA1, 0x02, 0x15, 0x00, 0x25, 0x01, 0x09, 0x47, 0x09, 0x42, 0x95, 0x02, 0x75, 0x01,
    0x81, 0x02, 0x25, 0x05, 0x09, 0x51, 0x75, 0x06, 0x95, 0x01, 0x81, 0x02, 0x05, 0x01, 0x26, 0xFF,
    0x0F, 0x46, 0x00, 0x04, 0x55, 0x0E, 0x65, 0x11, 0x75, 0x0C, 0x09, 0x30, 0x81, 0x02, 0x46, 0x00,
    0x02, 0x09, 0x31, 0x81, 0x02, 0xC0, //
    // The second one.
    0x05, 0x0D, 0x09, 0x22, 0xA1, 0x02, 0x25, 0x01, 0x09, 0x47, 0x09, 0x42, 0x95, 0x02, 0x75, 0x01,
    0x81, 0x02, 0x25, 0x05, 0x09, 0x51, 0x75, 0x06, 0x95, 0x01, 0x81, 0x02, 0x05, 0x01, 0x26, 0xFF,
    0x0F, 0x46, 0x00, 0x04, 0x75, 0x0C, 0x09, 0x30, 0x81, 0x02, 0x46, 0x00, 0x02, 0x09, 0x31, 0x81,
    0x02, 0xC0, //
    // How many there are, and the button.
    0x05, 0x0D, 0x09, 0x54, 0x25, 0x7F, 0x75, 0x07, 0x81, 0x02, 0x05, 0x09, 0x09, 0x01, 0x25, 0x01,
    0x75, 0x01, 0x81, 0x02, 0xC0, //
    // The settings.
    0x05, 0x0D, 0x09, 0x0E, 0xA1, 0x01, 0x85, 0x04, 0x09, 0x52, 0x25, 0x0A, 0x75, 0x08, 0xB1, 0x02,
    0x85, 0x05, 0x09, 0x57, 0x09, 0x58, 0x25, 0x01, 0x75, 0x01, 0x95, 0x02, 0xB1, 0x02, 0xC0,
];

pub fn self_test() {
    let layout = Layout::new(EXAMPLE).expect("this is a touchpad");
    assert_eq!(layout.size(), (102_400, 51_200));

    // A finger in the middle, and a palm in the last corner, with the button.
    let report = [
        3,
        0b0000_0111,
        0x00,
        0x08,
        0x80,
        0b0000_1010,
        0xFF,
        0xFF,
        0xFF,
        0x82,
    ];
    let contact = |id, x, y, is_finger| {
        Some(Contact {
            id,
            x,
            y,
            is_down: true,
            is_finger,
        })
    };
    let mut expected = Report {
        count: 2,
        button: true,
        ..Report::default()
    };
    expected.contacts[0] = contact(1, 51_212, 25_606, true);
    expected.contacts[1] = contact(2, 102_400, 51_200, false);
    assert_eq!(layout.read(&report), Some(expected));
    assert_eq!(layout.read(&[2, 0, 1, 1]), None, "for old systems");
    assert_eq!(layout.read(&report[..9]), None);

    let mut settings = layout.first_settings();
    let mut check = |expected: &[u8]| {
        let (kind, report, length) = settings.next().expect("there is one more");
        assert_eq!((kind, &report[..length]), (expected[0], expected));
    };
    check(&[4, 3]);
    check(&[5, 0b11]);
    assert_eq!(settings.count(), 0);

    assert_eq!(Layout::new(&EXAMPLE[..50]), None, "just a mouse");
    for offset in 0..EXAMPLE.len() {
        for value in [0, 0x7F, 0xFE, 0xFF] {
            let mut damaged = [0; 256];
            let damaged = &mut damaged[..EXAMPLE.len()];
            damaged.copy_from_slice(EXAMPLE);
            damaged[offset] = value;
            if let Some(layout) = Layout::new(damaged) {
                let _ = layout.read(&[0xFF; 10]);
                layout.first_settings().for_each(drop);
            }
        }
        let _ = Layout::new(&EXAMPLE[..offset]);
    }
}

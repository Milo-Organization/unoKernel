//! Mice, tablets and everything else that points at one place at a time.

use super::{
    Direction, FIRST_BUTTON, Field, Found, MOUSE, POINTER, WHEEL, X, Y, read_bits, read_description,
};
use crate::input::mouse::{self, Motion};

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

/// A change with eight bits.
const fn change(offset: usize) -> Field {
    Field {
        offset,
        size: 8,
        low: -127,
        high: 127,
        is_relative: true,
        length: 0,
    }
}

impl Layout {
    /// What every mouse can do for the sake of old firmware.
    pub const SIMPLE_MOUSE: Self = Self {
        kind: None,
        x: change(8),
        y: change(16),
        wheel: None,
        buttons: Some((0, 3)),
    };

    /// Reads the description of a device's reports. Returns nothing if it does
    /// not point at anything.
    pub fn new(description: &[u8]) -> Option<Self> {
        // Each has the kind of report that it is in.
        let (mut x, mut y, mut wheel) = (None, None, None);
        let mut buttons = None;
        read_description(description, |found: Found| {
            let is_mouse = found.groups.contains(MOUSE) || found.groups.contains(POINTER);
            if !is_mouse || found.direction != Direction::Input {
                return;
            }
            let field = (found.kind, found.field);
            match found.usage {
                X => x = x.or(Some(field)),
                Y => y = y.or(Some(field)),
                WHEEL => wheel = wheel.or(Some(field)),
                FIRST_BUTTON if found.field.size == 1 && buttons.is_none() => {
                    buttons = Some((found.kind, found.field.offset, found.left.min(8)));
                }
                _ => {}
            }
        })?;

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
        let position = |field: &Field| Some(field.read_position(report, 0xFFFF)? as u16);
        let motion = if self.x.is_relative {
            Motion::By(self.x.read(report)?, self.y.read(report)?)
        } else {
            Motion::To(position(&self.x)?, position(&self.y)?)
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
        wheel: Some(change(24)),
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

//! Turns the reports of USB keyboards into the codes that PS/2 ones send, so
//! that both work the same from there on.

use crate::cpu::timer;
use crate::input::keyboard;

/// Lists all keys that are down: a bit for each of the keys that change others,
/// a byte without meaning, and up to six more keys.
type Report = [u8; 8];

pub struct KeyState {
    last: Report,
    /// The key that was pressed last, and when to repeat it.
    held: Option<(u8, u64)>,
}

/// In milliseconds, until the first repetition and between the others.
const REPEAT_DELAY: u64 = 500;
const REPEAT_INTERVAL: u64 = 30;

/// Marks codes that need a prefix.
const PREFIXED: u8 = 0x80;
const RELEASED: u8 = 0x80;

/// Control, Shift, Alt and the logo key, first on the left and then on the
/// right.
const MODIFIERS: [u8; 8] = [
    0x1D,
    0x2A,
    0x38,
    0x5B | PREFIXED,
    0x1D | PREFIXED,
    0x36,
    0x38 | PREFIXED,
    0x5C | PREFIXED,
];

/// The number of the first key in `CODES`. Lower ones stand for errors.
const FIRST_KEY: u8 = 0x04;

/// The code of each key, or zero if it would not do anything.
const CODES: [u8; 97] = [
    // A to Z
    0x1E,
    0x30,
    0x2E,
    0x20,
    0x12,
    0x21,
    0x22,
    0x23,
    0x17,
    0x24,
    0x25,
    0x26,
    0x32, //
    0x31,
    0x18,
    0x19,
    0x10,
    0x13,
    0x1F,
    0x14,
    0x16,
    0x2F,
    0x11,
    0x2D,
    0x15,
    0x2C, //
    // 1 to 9 and 0
    0x02,
    0x03,
    0x04,
    0x05,
    0x06,
    0x07,
    0x08,
    0x09,
    0x0A,
    0x0B, //
    // Enter, Escape, Backspace, Tab, Space
    0x1C,
    0x01,
    0x0E,
    0x0F,
    0x39, //
    // - = [ ] \ and that again on other layouts, ; ' ` , . /
    0x0C,
    0x0D,
    0x1A,
    0x1B,
    0x2B,
    0x2B,
    0x27,
    0x28,
    0x29,
    0x33,
    0x34,
    0x35, //
    // Caps Lock, F1 to F12
    0x3A,
    0x3B,
    0x3C,
    0x3D,
    0x3E,
    0x3F,
    0x40,
    0x41,
    0x42,
    0x43,
    0x44,
    0x57,
    0x58, //
    // Print Screen, Scroll Lock, Pause, and the block around the arrows
    0x37 | PREFIXED,
    0x46,
    0, // Pause has a code like no other key, which nothing here needs.
    0x52 | PREFIXED,
    0x47 | PREFIXED,
    0x49 | PREFIXED,
    0x53 | PREFIXED,
    0x4F | PREFIXED,
    0x51 | PREFIXED,
    0x4D | PREFIXED,
    0x4B | PREFIXED,
    0x50 | PREFIXED,
    0x48 | PREFIXED, //
    // The number pad: Num Lock / * - + Enter, 1 to 9, 0 and .
    0x45,
    0x35 | PREFIXED,
    0x37,
    0x4A,
    0x4E,
    0x1C | PREFIXED, //
    0x4F,
    0x50,
    0x51,
    0x4B,
    0x4C,
    0x4D,
    0x47,
    0x48,
    0x49,
    0x52,
    0x53, //
    // An extra key on other layouts
    0x56,
];

fn send(code: u8, pressed: bool, output: &mut impl FnMut(u8)) {
    if code == 0 {
        return;
    }
    if code & PREFIXED != 0 {
        output(0xE0);
    }
    output(code & !PREFIXED | if pressed { 0 } else { RELEASED });
}

fn code_of(key: u8) -> u8 {
    match key {
        // Two keys that only keyboards from Brazil have.
        0x85 => return 0x7E,
        0x87 => return 0x73,
        _ => {}
    }
    let index = key.checked_sub(FIRST_KEY).map(usize::from);
    index.and_then(|i| CODES.get(i)).copied().unwrap_or(0)
}

impl KeyState {
    pub const fn new() -> Self {
        Self {
            last: [0; 8],
            held: None,
        }
    }

    pub fn update(&mut self, report: Report) {
        self.compare(report, &mut keyboard::handle_code);
    }

    /// Sends the codes for everything that is different from the last report.
    fn compare(&mut self, report: Report, output: &mut impl FnMut(u8)) {
        let is_key = |key: &u8| *key >= FIRST_KEY;
        // With too many keys down, a keyboard cannot tell which ones they are.
        if report[2..].contains(&1) {
            return;
        }
        for (bit, code) in MODIFIERS.into_iter().enumerate() {
            let pressed = report[0] >> bit & 1 != 0;
            if pressed != (self.last[0] >> bit & 1 != 0) {
                send(code, pressed, output);
            }
        }
        for &key in self.last[2..].iter().filter(|&key| is_key(key)) {
            if !report[2..].contains(&key) {
                send(code_of(key), false, output);
                self.held = self.held.filter(|&(held, _)| held != key);
            }
        }
        for &key in report[2..].iter().filter(|&key| is_key(key)) {
            if !self.last[2..].contains(&key) {
                send(code_of(key), true, output);
                self.held = Some((key, timer::milliseconds() + REPEAT_DELAY));
            }
        }
        self.last = report;
    }

    pub fn release_all(&mut self) {
        self.update([0; 8]);
    }

    /// Repeats a key that is held down, which PS/2 keyboards do by themselves.
    pub fn repeat(&mut self) {
        let now = timer::milliseconds();
        if let Some((key, next)) = &mut self.held
            && now >= *next
        {
            *next = now + REPEAT_INTERVAL;
            send(code_of(*key), true, &mut keyboard::handle_code);
        }
    }
}

pub fn self_test() {
    let mut state = KeyState::new();
    let mut check = |report: Report, expected: &[u8]| {
        let (mut codes, mut count) = ([0; 32], 0);
        state.compare(report, &mut |code| {
            codes[count] = code;
            count += 1;
        });
        assert_eq!(&codes[..count], expected, "for {report:x?}");
    };
    check([0, 0, 0x04, 0, 0, 0, 0, 0], &[0x1E]);
    check([0, 0, 0x04, 0, 0, 0, 0, 0], &[]);
    // The next key can come before the last one is released.
    check([0, 0, 0x04, 0x05, 0, 0, 0, 0], &[0x30]);
    check([0, 0, 0x05, 0, 0, 0, 0, 0], &[0x9E]);
    check([0x02, 0, 0x05, 0x1E, 0, 0, 0, 0], &[0x2A, 0x02]);
    check([0, 0, 1, 1, 1, 1, 1, 1], &[]);
    check(
        [0x40, 0, 0x58, 0, 0, 0, 0, 0],
        &[0xAA, 0xE0, 0x38, 0xB0, 0x82, 0xE0, 0x1C],
    );
    check([0; 8], &[0xE0, 0xB8, 0xE0, 0x9C]);
    check([0, 0, 0x4F, 0xFF, 0x03, 0x64, 0, 0], &[0xE0, 0x4D, 0x56]);
    check([0; 8], &[0xE0, 0xCD, 0xD6]);
    check([0x88, 0, 0, 0, 0, 0, 0, 0], &[0xE0, 0x5B, 0xE0, 0x5C]);
    check([0; 8], &[0xE0, 0xDB, 0xE0, 0xDC]);
}

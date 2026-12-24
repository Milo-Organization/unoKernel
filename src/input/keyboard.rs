//! Keys from every keyboard. All drivers send the codes that PS/2 keyboards use,
//! and this turns them into characters.

use crate::cpu::timer;
use crate::util::sync::SpinLock;
use crate::{console::log, process::task};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Character(char),
    Enter,
    Backspace,
    /// Control and C, which stops a program.
    Stop,
}

impl Key {
    /// What programs get for it.
    pub fn character(self) -> char {
        match self {
            Self::Character(character) => character,
            Self::Enter => '\n',
            Self::Backspace => '\u{8}',
            Self::Stop => '\u{3}',
        }
    }
}

const QUEUE_SIZE: usize = 128;

static DECODER: SpinLock<Decoder> = SpinLock::new(Decoder::new());

/// Handles a code, from any keyboard.
pub fn handle_code(code: u8) {
    match DECODER.lock().decode(code) {
        Some(Key::Stop) => task::stop_focused(),
        Some(key) => {
            KEYS.lock().push(key);
            task::notify();
        }
        None => {}
    }
}

/// Keys that nobody has asked for yet.
struct KeyQueue {
    keys: [Key; QUEUE_SIZE],
    start: usize,
    length: usize,
}

static KEYS: SpinLock<KeyQueue> = SpinLock::new(KeyQueue {
    keys: [Key::Enter; QUEUE_SIZE],
    start: 0,
    length: 0,
});

impl KeyQueue {
    /// Ignores the key if there are too many, like a PC that beeps.
    fn push(&mut self, key: Key) {
        if self.length < QUEUE_SIZE {
            self.keys[(self.start + self.length) % QUEUE_SIZE] = key;
            self.length += 1;
        }
    }

    fn pop(&mut self) -> Option<Key> {
        self.length = self.length.checked_sub(1)?;
        let key = self.keys[self.start];
        self.start = (self.start + 1) % QUEUE_SIZE;
        Some(key)
    }
}

/// Waits for a key, and shows where it will go. Only the task that has the
/// keyboard gets any. Returns nothing at the time `until`, or when the task
/// should stop.
pub fn read_key(until: Option<u64>) -> Option<Key> {
    /// The mark is there for half of the time.
    const BLINK: u64 = 500;
    loop {
        let now = timer::milliseconds();
        if task::has_focus() {
            log::show_cursor((now / BLINK).is_multiple_of(2));
        }
        let next_change = (now / BLINK + 1) * BLINK;
        let mut key = None;
        task::wait_for(Some(until.unwrap_or(u64::MAX).min(next_change)), || {
            if task::has_focus() {
                key = KEYS.lock().pop();
            }
            key.is_some()
        });
        let is_late = until.is_some_and(|until| timer::milliseconds() >= until);
        if key.is_some() || is_late || task::is_stopping() {
            return key;
        }
    }
}

/// Turns codes into keys, for the US layout.
struct Decoder {
    left_shift: bool,
    right_shift: bool,
    control: bool,
    alt: bool,
    caps_lock: bool,
    /// Holding Caps Lock down repeats its code, which must not switch it again.
    caps_lock_held: bool,
    /// The last code was a prefix, which gives the next one another meaning.
    extended: bool,
    /// Codes to ignore. Pause sends a long sequence of its own.
    skip: u8,
}

/// What each code types, without and with Shift. Zero stands for keys that do
/// not type anything.
const PLAIN: &[u8; 58] =
    b"\0\x001234567890-=\x08\0qwertyuiop[]\n\0asdfghjkl;'`\0\\zxcvbnm,./\0*\0 ";
const SHIFTED: &[u8; 58] =
    b"\0\0!@#$%^&*()_+\x08\0QWERTYUIOP{}\n\0ASDFGHJKL:\"~\0|ZXCVBNM<>?\0*\0 ";
/// The number pad, starting at code 0x47. It always types numbers.
const NUMBER_PAD: &[u8; 13] = b"789-456+1230.";

const RELEASED: u8 = 0x80;

impl Decoder {
    const fn new() -> Self {
        Self {
            left_shift: false,
            right_shift: false,
            control: false,
            alt: false,
            caps_lock: false,
            caps_lock_held: false,
            extended: false,
            skip: 0,
        }
    }

    fn decode(&mut self, code: u8) -> Option<Key> {
        if self.skip > 0 {
            self.skip -= 1;
            return None;
        }
        match code {
            0xE0 => {
                self.extended = true;
                return None;
            }
            0xE1 => {
                self.skip = 2;
                return None;
            }
            _ => {}
        }
        let extended = core::mem::take(&mut self.extended);
        let pressed = code & RELEASED == 0;
        let code = code & !RELEASED;
        match (extended, code) {
            (false, 0x2A) => self.left_shift = pressed,
            (false, 0x36) => self.right_shift = pressed,
            (_, 0x1D) => self.control = pressed,
            (_, 0x38) => self.alt = pressed,
            (false, 0x3A) => {
                if pressed && !self.caps_lock_held {
                    self.caps_lock = !self.caps_lock;
                }
                self.caps_lock_held = pressed;
            }
            (false, 0x2E) if pressed && self.control => return Some(Key::Stop),
            _ if pressed && !self.control && !self.alt => return self.key(extended, code),
            _ => {}
        }
        None
    }

    fn key(&self, extended: bool, code: u8) -> Option<Key> {
        let shift = self.left_shift || self.right_shift;
        let index = usize::from(code);
        let character = match (extended, code) {
            // These exist twice, with a prefix for the one on the number pad.
            (true, 0x1C) => b'\n',
            (true, 0x35) => b'/',
            (true, _) => return None,
            (false, 0x47..=0x53) => NUMBER_PAD[index - 0x47],
            _ => {
                let plain = *PLAIN.get(index)?;
                if shift != (self.caps_lock && plain.is_ascii_alphabetic()) {
                    SHIFTED[index]
                } else {
                    plain
                }
            }
        };
        match character {
            0 => None,
            b'\n' => Some(Key::Enter),
            0x08 => Some(Key::Backspace),
            character => Some(Key::Character(character.into())),
        }
    }
}

pub fn self_test() {
    let types = |codes: &[u8], expected: &str| {
        let mut decoder = Decoder::new();
        let mut keys = codes.iter().filter_map(|&code| decoder.decode(code));
        for character in expected.chars() {
            let key = match character {
                '\n' => Key::Enter,
                '\u{8}' => Key::Backspace,
                character => Key::Character(character),
            };
            assert_eq!(keys.next(), Some(key), "in {expected:?}");
        }
        assert_eq!(keys.next(), None, "after {expected:?}");
    };
    types(&[0x1E, 0x9E, 0x02, 0x39, 0x1C, 0x0E], "a1 \n\u{8}");
    // Either Shift, and both at once.
    types(&[0x2A, 0x1E, 0x02, 0x36, 0xAA, 0x1E, 0xB6, 0x1E], "A!Aa");
    // Caps Lock, held down for a while, only affects letters.
    types(&[0x3A, 0x3A, 0xBA, 0x1E, 0x02, 0x2A, 0x1E, 0x02], "A1a!");
    types(&[0x3A, 0xBA, 0x3A, 0xBA, 0x1E], "a");
    // Control and Alt type nothing, and neither do arrow keys.
    types(&[0x1D, 0x1E, 0x9D, 0xE0, 0x38, 0x1E, 0xE0, 0xB8, 0x1E], "a");
    types(
        &[0xE0, 0x48, 0xE0, 0xC8, 0x48, 0xE0, 0x35, 0xE0, 0x1C],
        "8/\n",
    );
    // Pause must not leave Control pressed.
    types(&[0xE1, 0x1D, 0x45, 0xE1, 0x9D, 0xC5, 0x1E], "a");
    types(&[0x32, 0x2C, 0x35, 0x28, 0x29, 0x2B, 0x7F], "mz/'`\\");
    let mut decoder = Decoder::new();
    assert_eq!(decoder.decode(0x1D), None);
    assert_eq!(decoder.decode(0x2E), Some(Key::Stop));
}

/// The next key, for the tests of the drivers.
pub fn take_key() -> Option<Key> {
    KEYS.lock().pop()
}

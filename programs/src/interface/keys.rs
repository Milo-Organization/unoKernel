//! Numbers for keys, as `KeyEvent::code` has them.

use crate::abi::KeyEvent;

pub const ESCAPE: u16 = 0x01;
pub const BACKSPACE: u16 = 0x0E;
pub const TAB: u16 = 0x0F;
pub const SPACE: u16 = 0x39;
pub const ENTER: u16 = 0x1C;
pub const ALT: u16 = 0x38;
pub const F4: u16 = 0x3E;
pub const F5: u16 = 0x3F;
pub const HOME: u16 = KeyEvent::EXTENDED | 0x47;
pub const UP: u16 = KeyEvent::EXTENDED | 0x48;
pub const PAGE_UP: u16 = KeyEvent::EXTENDED | 0x49;
pub const LEFT: u16 = KeyEvent::EXTENDED | 0x4B;
pub const RIGHT: u16 = KeyEvent::EXTENDED | 0x4D;
pub const END: u16 = KeyEvent::EXTENDED | 0x4F;
pub const DOWN: u16 = KeyEvent::EXTENDED | 0x50;
pub const PAGE_DOWN: u16 = KeyEvent::EXTENDED | 0x51;
pub const DELETE: u16 = KeyEvent::EXTENDED | 0x53;
pub const RIGHT_ALT: u16 = KeyEvent::EXTENDED | 0x38;
pub const LEFT_WINDOWS: u16 = KeyEvent::EXTENDED | 0x5B;
pub const RIGHT_WINDOWS: u16 = KeyEvent::EXTENDED | 0x5C;
/// The button that turns the device on. It only gets pressed, never released.
pub const POWER: u16 = KeyEvent::POWER;

/// What a terminal sends for keys that do not type anything. These characters are
/// for private use, so no text has them.
pub const TYPED_UP: char = '\u{F700}';
pub const TYPED_DOWN: char = '\u{F701}';
pub const TYPED_LEFT: char = '\u{F702}';
pub const TYPED_RIGHT: char = '\u{F703}';
pub const TYPED_DELETE: char = '\u{F728}';
pub const TYPED_HOME: char = '\u{F729}';
pub const TYPED_END: char = '\u{F72B}';
/// Tells a terminal to show the cursor this many characters before the end of the
/// line, until the next character comes.
pub fn cursor_back(count: usize) -> char {
    char::from_u32(CURSOR_BACK + count.min(255) as u32).unwrap_or('\0')
}

/// How far, if a character is from `cursor_back`.
pub fn cursor_distance(character: char) -> Option<usize> {
    let distance = u32::from(character).checked_sub(CURSOR_BACK)?;
    (distance < 256).then_some(distance as usize)
}

/// These are for private use as well.
const CURSOR_BACK: u32 = 0xF800;

/// Control and C, if there is no program to stop.
pub const TYPED_STOP: char = '\u{3}';

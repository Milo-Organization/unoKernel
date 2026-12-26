//! The screen, the keyboard and the mouse.

/// Pixels to draw. Each has 32 bits, with blue in the lowest 8, then green and red.
/// The highest ones do not matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Picture {
    /// The address of the first one, which is at the top left.
    pub pixels: u64,
    /// How many there are from one row to the next.
    pub stride: u32,
    pub width: u32,
    pub height: u32,
    /// Where on the screen it goes, from the top left.
    pub x: u32,
    pub y: u32,
    pub reserved: u32,
}

/// A key that someone has pressed or released.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    /// Which key it is. These are the codes of PS/2 keyboards (set 1), and say
    /// where a key is, not what is printed on it. Keys with the prefix E0 have
    /// `EXTENDED` added to them.
    pub code: u16,
    /// Holding a key down presses it again and again.
    pub is_pressed: bool,
    /// The keys that are held down now, from the numbers below.
    pub held: u8,
    /// What it types, or zero. Control and Alt do not change it, except that it is
    /// a Latin letter with them on layouts that have others. On many
    /// layouts the right Alt key is no Alt, and does. An accent that waits for a
    /// letter comes together with that one. If they do not fit, the accent comes
    /// first, with the code zero.
    pub character: char,
}

impl KeyEvent {
    pub const NOTHING: Self = Self {
        code: 0,
        is_pressed: false,
        held: 0,
        character: '\0',
    };

    pub const EXTENDED: u16 = 0x100;

    /// The button that turns the device on. It only gets pressed, never released.
    pub const POWER: u16 = Self::EXTENDED | 0x5E;

    pub const SHIFT: u8 = 1 << 0;

    pub const CONTROL: u8 = 1 << 1;

    pub const ALT: u8 = 1 << 2;

    pub const WINDOWS: u8 = 1 << 3;

    pub const CAPS_LOCK: u8 = 1 << 4;

    pub fn to_code(self) -> u64 {
        u64::from(self.code)
            | u64::from(self.is_pressed) << 16
            | u64::from(self.held) << 24
            | u64::from(self.character) << 32
    }

    /// The small letter for shortcuts, which are the same with Shift and Caps Lock.
    #[allow(dead_code, reason = "only programs need this")]
    pub fn letter(self) -> char {
        self.character.to_ascii_lowercase()
    }

    #[allow(dead_code, reason = "only programs need this")]
    pub fn from_code(code: u64) -> Self {
        Self {
            code: code as u16,
            is_pressed: code >> 16 & 1 != 0,
            held: (code >> 24) as u8,
            character: char::from_u32((code >> 32) as u32).unwrap_or('\0'),
        }
    }
}

/// What the mouse is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mouse {
    /// Where the pointer is, in pixels from the top left of the screen.
    pub x: u16,
    pub y: u16,
    /// A bit for each button that is held down: left, right, middle, and others.
    pub buttons: u8,
    /// Goes up when the wheel turns away from the person, and down when it turns
    /// back. It starts over at both ends, so only the difference matters.
    pub wheel: u8,
    /// Counts how often a button was pressed, and starts over as well.
    pub presses: u8,
}

impl Mouse {
    pub fn to_code(self) -> u64 {
        u64::from(self.x)
            | u64::from(self.y) << 16
            | u64::from(self.buttons) << 32
            | u64::from(self.wheel) << 40
            | u64::from(self.presses) << 48
    }

    pub fn from_code(code: u64) -> Self {
        Self {
            x: code as u16,
            y: (code >> 16) as u16,
            buttons: (code >> 32) as u8,
            wheel: (code >> 40) as u8,
            presses: (code >> 48) as u8,
        }
    }
}

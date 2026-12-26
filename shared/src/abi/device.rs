//! The device itself: the clock, the battery, and disks to install on.

/// A bit more than a day, for clocks that are just wrong.
pub const MOST_CLOCK_SHIFT: i32 = 1560;

/// A built-in disk, and what installing the kernel there would do.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstallPlace {
    pub id: u64,
    /// All sizes are in bytes.
    pub size: u64,
    /// How much it would take from the space that belongs to no partition.
    pub room: u64,
    /// One of the numbers below.
    pub state: u32,
    pub model_length: u32,
    pub model: [u8; 64],
}

impl InstallPlace {
    pub const READY: u32 = 0;

    /// The kernel is there already, and gets replaced. All files stay.
    pub const UPDATE: u32 = 1;

    /// The partitions of others take all the space.
    pub const NO_ROOM: u32 = 2;

    /// The disk has something on it, but not the table that this needs.
    pub const OTHER_TABLE: u32 = 3;

    pub const DAMAGED: u32 = 4;

    pub const EMPTY: Self = Self {
        id: 0,
        size: 0,
        room: 0,
        state: Self::READY,
        model_length: 0,
        model: [0; 64],
    };

    #[allow(dead_code, reason = "only programs need this")]
    pub fn model(&self) -> &str {
        let model = self.model.get(..self.model_length as usize);
        str::from_utf8(model.unwrap_or(&[])).unwrap_or("")
    }
}

/// The battery, the charger and the lid. Desktops have none of them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerInfo {
    /// These bits: `HAS_BATTERY` and the ones after it.
    pub state: u32,
    /// How full the batteries are, from 0 to 100.
    pub percent: u32,
    /// How long they last, or how long it takes to charge them. Zero if that is
    /// not known.
    pub minutes: u32,
    pub reserved: u32,
}

impl PowerInfo {
    pub const HAS_BATTERY: u32 = 1 << 0;

    pub const CHARGING: u32 = 1 << 1;

    /// The device runs on its battery.
    pub const DISCHARGING: u32 = 1 << 2;

    pub const HAS_LID: u32 = 1 << 3;

    pub const LID_CLOSED: u32 = 1 << 4;

    /// Is one of the constants true?
    pub fn is(&self, state: u32) -> bool {
        self.state & state != 0
    }
}

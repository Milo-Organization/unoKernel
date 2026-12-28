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

    /// The device can tell whether its charger is there.
    pub const HAS_CHARGER: u32 = 1 << 5;

    pub const PLUGGED_IN: u32 = 1 << 6;

    /// The battery itself says that it cannot go on for long.
    pub const CRITICAL: u32 = 1 << 7;

    /// The device saves power, and programs should do the same.
    pub const SAVING: u32 = 1 << 8;

    /// Is one of the constants true?
    pub fn is(&self, state: u32) -> bool {
        self.state & state != 0
    }
}

/// One battery of the device. A number that nobody knows is zero.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatteryInfo {
    /// `PowerInfo::CHARGING` or `PowerInfo::DISCHARGING`, or none of them.
    pub state: u32,
    /// How full it is, from 0 to 100.
    pub percent: u32,
    /// How much still fits in there, from 0 to 100. It was 100 when it was new.
    pub health: u32,
    /// How often it was charged.
    pub cycles: u32,
    /// What is in there, in milliwatt hours.
    pub left: u32,
    /// What fits in there, and what did when it was new.
    pub full: u32,
    pub new: u32,
    /// How fast it is charged or used, in milliwatts.
    pub rate: u32,
    /// In millivolts.
    pub voltage: u32,
    pub model_length: u32,
    pub kind_length: u32,
    pub maker_length: u32,
    pub model: [u8; 32],
    /// What it is made of, such as "LION".
    pub kind: [u8; 16],
    pub maker: [u8; 32],
}

impl BatteryInfo {
    pub const EMPTY: Self = Self {
        state: 0,
        percent: 0,
        health: 0,
        cycles: 0,
        left: 0,
        full: 0,
        new: 0,
        rate: 0,
        voltage: 0,
        model_length: 0,
        kind_length: 0,
        maker_length: 0,
        model: [0; 32],
        kind: [0; 16],
        maker: [0; 32],
    };

    pub fn model(&self) -> &str {
        text(&self.model, self.model_length)
    }

    #[allow(dead_code, reason = "only programs need this")]
    pub fn kind(&self) -> &str {
        text(&self.kind, self.kind_length)
    }

    pub fn maker(&self) -> &str {
        text(&self.maker, self.maker_length)
    }
}

fn text(bytes: &[u8], length: u32) -> &str {
    let bytes = bytes.get(..length as usize);
    str::from_utf8(bytes.unwrap_or(&[])).unwrap_or("")
}

/// How full the batteries were at some time.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerSample {
    pub percent: u8,
    pub is_plugged_in: u8,
}

impl PowerSample {
    /// The time between two of them.
    pub const MINUTES: u32 = 2;

    pub const EMPTY: Self = Self {
        percent: 0,
        is_plugged_in: 0,
    };
}

/// As many as there are for one day.
pub const POWER_SAMPLES: usize = 24 * 60 / PowerSample::MINUTES as usize;

/// When the device saves power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerSaver {
    /// All the time.
    pub is_on: bool,
    /// While it runs on a battery that has at most this much, in percent. Zero is never.
    pub below: u8,
}

impl PowerSaver {
    pub const DEFAULT: Self = Self {
        is_on: false,
        below: 20,
    };

    pub const fn to_code(self) -> u64 {
        self.is_on as u64 | (self.below as u64) << 8
    }

    pub fn from_code(code: u64) -> Option<Self> {
        let below = u8::try_from(code >> 8).ok().filter(|&below| below <= 100)?;
        let is_on = match code as u8 {
            0 => false,
            1 => true,
            _ => return None,
        };
        Some(Self { is_on, below })
    }
}

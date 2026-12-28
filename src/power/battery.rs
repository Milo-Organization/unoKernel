//! Batteries and the charger: what the firmware says about them, and what that means.

use super::Firmware;
use super::aml::{NodeId, Value};
use crate::abi::{BatteryInfo, PowerInfo};
use crate::util::sync::SpinLock;

pub const MOST: usize = 4;

/// What the last look at each battery has shown. They keep their places, so that a
/// missing one leaves a gap.
static ALL: SpinLock<[Option<BatteryInfo>; MOST]> = SpinLock::new([None; MOST]);

/// The batteries that are there, by their place from zero on.
pub fn get(place: u64) -> Option<BatteryInfo> {
    let all = *ALL.lock();
    all.into_iter().flatten().nth(usize::try_from(place).ok()?)
}

/// The numbers of a battery, all in the same unit.
#[derive(Clone, Copy, Default)]
struct Battery {
    is_charging: bool,
    is_discharging: bool,
    /// The battery itself says that it cannot go on for long.
    is_critical: bool,
    full: u64,
    left: u64,
    rate: u64,
}

/// Remembers how fast the batteries were used, because one look alone says little: it
/// changes with everything that the device does.
#[derive(Default)]
pub struct Rates {
    average: u64,
    /// Whether they were charging and discharging then.
    state: (bool, bool),
}

impl Rates {
    /// Adds what one look has shown, and returns what is usual.
    fn add(&mut self, rate: u64, state: (bool, bool)) -> u64 {
        /// About a minute, with one look every few seconds.
        const WEIGHT: u64 = 12;

        self.average = if self.state != state || self.average == 0 || rate == 0 {
            rate
        } else {
            (self.average * (WEIGHT - 1) + rate).div_ceil(WEIGHT)
        };
        self.state = state;
        self.average
    }
}

/// Looks at all batteries and the charger.
pub fn look(
    firmware: &mut Firmware,
    batteries: &[Option<NodeId>; MOST],
    chargers: &[Option<NodeId>; MOST],
    rates: &mut Rates,
) -> PowerInfo {
    let found = batteries.map(|id| look_at(firmware, id?));
    *ALL.lock() = found.map(|found| Some(found?.1));
    let mut info = combine(
        found.into_iter().flatten().map(|(battery, _)| battery),
        rates,
    );
    for &id in chargers.iter().flatten() {
        if let Ok(is_there) = firmware.get_integer(id, "_PSR") {
            info.state |= PowerInfo::HAS_CHARGER;
            if is_there == 1 {
                info.state |= PowerInfo::PLUGGED_IN;
            }
        }
    }
    // Some devices do not talk about a charger, but it has to be there.
    if info.is(PowerInfo::CHARGING) {
        info.state |= PowerInfo::PLUGGED_IN;
    }
    info
}

/// Numbers have 32 bits here, and this one means that nobody knows.
const UNKNOWN: u64 = u32::MAX as u64;

fn known(number: u64) -> Option<u64> {
    Some(number & UNKNOWN).filter(|&number| number != UNKNOWN)
}

fn look_at(firmware: &mut Firmware, id: NodeId) -> Option<(Battery, BatteryInfo)> {
    const IS_THERE: u64 = 1 << 4;
    const DISCHARGING: u64 = 1 << 0;
    const CHARGING: u64 = 1 << 1;
    const CRITICAL: u64 = 1 << 2;

    if firmware.get_integer(id, "_STA").ok()? & IS_THERE == 0 {
        return None;
    }
    let mut info = BatteryInfo::EMPTY;
    // The newer list has one more number in front, and some more in the middle.
    let (list, first, texts) = match firmware.get(id, "_BIX") {
        Ok(list @ Value::Package(_)) => (list, 1usize, 16),
        _ => (firmware.get(id, "_BIF").ok()?, 0, 9),
    };
    let mut number = |place: usize| known(firmware.integer_in(list, first + place).ok()?);
    // Zero says that all numbers are about power, and one that they are about current.
    let is_current = number(0) == Some(1);
    let new = number(1).filter(|&new| new > 0);
    let last = number(2).filter(|&last| last > 0);
    let usual_voltage = number(4).filter(|&voltage| voltage > 0);
    if first == 1 {
        info.cycles = number(7).unwrap_or(0) as u32;
    }
    // The model, then its serial number, which is nobody's business.
    info.model_length = copy_text(firmware, list, texts, &mut info.model);
    info.kind_length = copy_text(firmware, list, texts + 2, &mut info.kind);
    info.maker_length = copy_text(firmware, list, texts + 3, &mut info.maker);

    let list = firmware.get(id, "_BST").ok()?;
    let [state, rate, left, voltage] =
        [0, 1, 2, 3].map(|place| firmware.integer_in(list, place).ok().and_then(known));
    let state = state?;
    let battery = Battery {
        is_charging: state & CHARGING != 0,
        is_discharging: state & DISCHARGING != 0,
        is_critical: state & CRITICAL != 0,
        full: last.or(new)?,
        left: left?,
        // Some count down instead of up while they are in use.
        rate: rate.map_or(0, |rate| {
            u64::from((rate as u32 as i32).unsigned_abs()).min(rate)
        }),
    };
    // Programs only get to see power.
    let voltage = voltage.filter(|&voltage| voltage > 0);
    let factor = if is_current {
        usual_voltage.or(voltage).unwrap_or(0)
    } else {
        1000
    };
    let power = |number: u64| u32::try_from(number * factor / 1000).unwrap_or(0);
    if battery.is_charging {
        info.state |= PowerInfo::CHARGING;
    }
    if battery.is_discharging {
        info.state |= PowerInfo::DISCHARGING;
    }
    info.percent = percent(battery.left, battery.full);
    info.health = new.map_or(0, |new| percent(battery.full, new));
    info.left = power(battery.left.min(battery.full));
    info.full = power(battery.full);
    info.new = power(new.unwrap_or(0));
    info.rate = power(battery.rate);
    info.voltage = voltage.unwrap_or(0) as u32;
    Some((battery, info))
}

/// Copies a text without the space around it, and returns how long it is.
fn copy_text(firmware: &mut Firmware, list: Value, place: usize, to: &mut [u8]) -> u32 {
    let mut bytes = [0; 64];
    let length = firmware
        .part_of(list, place)
        .ok()
        .and_then(|text| firmware.copy_bytes(text, &mut bytes));
    let bytes = &bytes[..length.unwrap_or(0).min(64)];
    let bytes = bytes.split(|&byte| byte == 0).next().unwrap_or(&[]);
    let bytes = bytes.trim_ascii();
    // Anything else than plain letters would not be text for sure.
    if !bytes.iter().all(|byte| (b' '..=b'~').contains(byte)) {
        return 0;
    }
    let length = bytes.len().min(to.len());
    to[..length].copy_from_slice(&bytes[..length]);
    length as u32
}

fn percent(part: u64, whole: u64) -> u32 {
    if whole == 0 {
        return 0;
    }
    ((part.min(whole) * 100 + whole / 2) / whole) as u32
}

fn combine(batteries: impl Iterator<Item = Battery>, rates: &mut Rates) -> PowerInfo {
    let mut sum = Battery::default();
    let mut info = PowerInfo::default();
    for battery in batteries {
        info.state |= PowerInfo::HAS_BATTERY;
        sum.is_charging |= battery.is_charging;
        sum.is_discharging |= battery.is_discharging;
        sum.is_critical |= battery.is_critical;
        sum.full += battery.full;
        sum.left += battery.left.min(battery.full);
        sum.rate += battery.rate;
    }
    if sum.full == 0 {
        return info;
    }
    info.percent = percent(sum.left, sum.full);
    let missing = if sum.is_discharging {
        info.state |= PowerInfo::DISCHARGING;
        if sum.is_critical {
            info.state |= PowerInfo::CRITICAL;
        }
        sum.left
    } else if sum.is_charging {
        info.state |= PowerInfo::CHARGING;
        sum.full - sum.left
    } else {
        0
    };
    let rate = rates.add(sum.rate, (sum.is_charging, sum.is_discharging));
    info.minutes = (missing * 60).checked_div(rate).unwrap_or(0) as u32;
    info
}

pub fn self_test() {
    let look = |battery| combine([battery].into_iter(), &mut Rates::default());
    let battery = Battery {
        is_discharging: true,
        full: 50_000,
        left: 20_000,
        rate: 10_000,
        ..Battery::default()
    };
    let expected = PowerInfo {
        state: PowerInfo::HAS_BATTERY | PowerInfo::DISCHARGING,
        percent: 40,
        minutes: 120,
        reserved: 0,
    };
    assert_eq!(look(battery), expected);
    let charging = Battery {
        is_charging: true,
        is_discharging: false,
        // Some count more than what fits.
        left: 60_000,
        ..battery
    };
    let info = combine([charging, charging].into_iter(), &mut Rates::default());
    assert_eq!((info.percent, info.minutes), (100, 0));
    let nothing = combine([].into_iter(), &mut Rates::default());
    assert_eq!(nothing, PowerInfo::default());
    let broken = Battery {
        rate: 0,
        full: 0,
        ..battery
    };
    assert_eq!(look(broken).percent, 0);
    let critical = Battery {
        is_critical: true,
        ..battery
    };
    assert!(look(critical).is(PowerInfo::CRITICAL));

    // One busy moment hardly matters, but plugging in the charger does.
    let mut rates = Rates::default();
    let in_use = (false, true);
    assert_eq!(rates.add(6_000, in_use), 6_000);
    assert_eq!(rates.add(18_000, in_use), 7_000);
    assert_eq!(rates.add(30_000, (true, false)), 30_000);
}

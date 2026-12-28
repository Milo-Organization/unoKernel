//! Resting, for when nobody uses the device: the screen is black, all programs
//! stop where they are, and the timers slow down. Everything stays in memory, so
//! it goes on at once.
//!
//! This is not the sleep that ACPI has, which turns almost everything off. Many
//! laptops do not have that any more, and expect drivers for each of their parts
//! instead.

use crate::abi::PowerInfo;
use crate::boot::firmware;
use crate::console::log;
use crate::cpu::timer;
use crate::process::task;
use crate::{power, println};
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static IS_RESTING: AtomicBool = AtomicBool::new(false);
/// When it began, in milliseconds.
static START: AtomicU64 = AtomicU64::new(0);
/// The battery had more than `EMPTY_IN_USE` since the start. An old one can always say
/// that it is empty, and the device still has to work with it.
static HAD_ENOUGH: AtomicBool = AtomicBool::new(false);

/// Below this, in percent, it is better to turn the device off.
const EMPTY: u32 = 4;
/// The same while someone uses it. They get warnings before that.
const EMPTY_IN_USE: u32 = 2;
/// Whoever started this may still hold the key down.
const DEAF: u64 = 1_000;

pub fn is_resting() -> bool {
    IS_RESTING.load(Ordering::Relaxed)
}

/// From now on, only the kernel runs. A program that calls this has to give way
/// afterwards.
pub fn start() {
    if IS_RESTING.load(Ordering::Relaxed) {
        return;
    }
    println!("power: resting");
    START.store(timer::milliseconds(), Ordering::Relaxed);
    log::darken();
    IS_RESTING.store(true, Ordering::Relaxed);
}

pub fn end() {
    if IS_RESTING.swap(false, Ordering::Relaxed) {
        log::brighten();
        println!("power: awake");
        task::notify();
    }
}

/// Someone pressed a key or a button. Returns whether this only woke the device,
/// so that nobody else should hear about it.
pub fn on_press() -> bool {
    if !is_resting() {
        return false;
    }
    // In a bag, the lid can press keys.
    let is_closed = power::state().state & PowerInfo::LID_CLOSED != 0;
    let is_early = timer::milliseconds() < START.load(Ordering::Relaxed) + DEAF;
    if !is_closed && !is_early {
        end();
    }
    true
}

/// Follows the lid, and saves the battery from running empty.
pub fn follow(old: &PowerInfo, new: &PowerInfo) {
    let is_closed = |info: &PowerInfo| info.state & PowerInfo::LID_CLOSED != 0;
    if is_closed(new) != is_closed(old) {
        if is_closed(new) {
            start();
        } else {
            end();
        }
    }
    if new.is(PowerInfo::HAS_BATTERY) && new.percent > EMPTY_IN_USE {
        HAD_ENOUGH.store(true, Ordering::Relaxed);
    }
    let is_used_up = is_empty(new, EMPTY_IN_USE) && HAD_ENOUGH.load(Ordering::Relaxed);
    if (is_resting() && is_empty(new, EMPTY)) || is_used_up {
        println!("power: the battery is almost empty");
        firmware::power_off();
    }
}

fn is_empty(info: &PowerInfo, limit: u32) -> bool {
    info.is(PowerInfo::DISCHARGING) && info.percent <= limit
}

pub fn self_test() {
    let info = |state, percent| PowerInfo {
        state: PowerInfo::HAS_BATTERY | state,
        percent,
        ..PowerInfo::default()
    };
    assert!(is_empty(&info(PowerInfo::DISCHARGING, 4), EMPTY));
    assert!(!is_empty(&info(PowerInfo::DISCHARGING, 5), EMPTY));
    assert!(!is_empty(&info(PowerInfo::CHARGING, 1), EMPTY));
    assert!(!is_empty(&PowerInfo::default(), EMPTY));

    // The tasks of the kernel go on, and the screen comes back.
    start();
    assert!(is_resting() && on_press() && is_resting(), "too early");
    let before = timer::milliseconds();
    task::sleep(DEAF + 100);
    assert!(timer::milliseconds() >= before + DEAF);
    assert!(on_press() && !is_resting() && !on_press());
}

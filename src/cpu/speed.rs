//! How fast the processors run. They choose that by themselves, but can be told to stay
//! slow, which takes a lot less power.
//!
//! Each processor can only change its own speed, so they all do that with their next
//! tick. Nothing is ever changed before someone wants to save power for the first time.

use super::{processors, registers};
use core::arch::x86_64::{__cpuid, __cpuid_count};
use core::sync::atomic::{AtomicBool, Ordering};

static IS_SLOW: AtomicBool = AtomicBool::new(false);

/// The registers that a processor has for this.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    /// AMD: a few speeds, and number zero is the fastest.
    Steps,
    /// Newer ones from Intel: they get a range, and find the best speed in there.
    Range,
    /// Older ones from Intel: a multiple of 100 MHz.
    Multiple,
}

/// The most and the current of the `Steps`, and where to choose one.
const MOST_STEPS: u32 = 0xC001_0061;
const STEP: u32 = 0xC001_0062;

/// Turns on the `Range`, which stays on until a restart.
const USE_RANGE: u32 = 0x770;
const POSSIBLE_RANGE: u32 = 0x771;
const RANGE: u32 = 0x774;

const POSSIBLE_MULTIPLES: u32 = 0xCE;
const MULTIPLE: u32 = 0x199;

fn way() -> Option<Way> {
    let general = __cpuid(0);
    let features = __cpuid(1).ecx;
    // In a virtual machine, the real processor belongs to someone else.
    if features & 1 << 31 != 0 {
        return None;
    }
    let maker = [general.ebx, general.edx, general.ecx].map(u32::to_le_bytes);
    match maker.as_flattened() {
        b"AuthenticAMD" => {
            const POWER: u32 = 0x8000_0007;
            let has_steps = __cpuid(0x8000_0000).eax >= POWER && __cpuid(POWER).edx & 1 << 7 != 0;
            has_steps.then_some(Way::Steps)
        }
        b"GenuineIntel" => {
            let has_range = general.eax >= 6 && __cpuid_count(6, 0).eax & 1 << 7 != 0;
            // Those with SSE 4.2 are new enough to say what is possible.
            let has_multiples = features & 1 << 7 != 0 && features & 1 << 20 != 0;
            if has_range {
                Some(Way::Range)
            } else {
                has_multiples.then_some(Way::Multiple)
            }
        }
        _ => None,
    }
}

/// Lets all processors be slow from their next tick on, or as fast as before.
pub fn set_slow(is_slow: bool) {
    IS_SLOW.store(is_slow, Ordering::Relaxed);
}

/// Called with each tick.
pub fn follow() {
    let is_slow = IS_SLOW.load(Ordering::Relaxed);
    let processor = processors::this();
    if processor.is_slow.swap(is_slow, Ordering::Relaxed) == is_slow {
        return;
    }
    let Some(way) = way() else {
        return;
    };
    let normal = &processor.normal_speed;
    // SAFETY: the processor says that it has these registers, and only gets values
    // that it calls possible, or that were there before.
    unsafe {
        match way {
            Way::Steps => {
                if is_slow {
                    normal.store(registers::read(STEP), Ordering::Relaxed);
                    registers::write(STEP, slowest_step(registers::read(MOST_STEPS)));
                } else {
                    registers::write(STEP, normal.load(Ordering::Relaxed));
                }
            }
            Way::Range => {
                registers::write(USE_RANGE, 1);
                let possible = registers::read(POSSIBLE_RANGE);
                registers::write(RANGE, range(possible, is_slow));
            }
            Way::Multiple => {
                if is_slow {
                    normal.store(registers::read(MULTIPLE), Ordering::Relaxed);
                    let possible = registers::read(POSSIBLE_MULTIPLES);
                    registers::write(MULTIPLE, slow_multiple(possible));
                } else {
                    registers::write(MULTIPLE, normal.load(Ordering::Relaxed));
                }
            }
        }
    }
}

fn slowest_step(steps: u64) -> u64 {
    steps >> 4 & 0b111
}

/// The least and the most that it may use, and what matters more to it: zero is speed,
/// and 255 is power.
fn range(possible: u64, is_slow: bool) -> u64 {
    let [most, steady, efficient, least, ..] = possible.to_le_bytes();
    if is_slow {
        let most_now = (steady / 2).max(efficient).max(least).min(most.max(least));
        u64::from_le_bytes([least, most_now, 0, 0xFF, 0, 0, 0, 0])
    } else {
        u64::from_le_bytes([least, most, 0, 0x80, 0, 0, 0, 0])
    }
}

/// In the middle between the best one for the battery and the fastest steady one.
fn slow_multiple(possible: u64) -> u64 {
    let bytes = possible.to_le_bytes();
    let (steady, efficient) = (u64::from(bytes[1]), u64::from(bytes[5]));
    ((steady + efficient.min(steady)) / 2) << 8
}

pub fn self_test() {
    // What a few real processors say about themselves.
    assert_eq!(slowest_step(0x20), 2);
    let possible = u64::from_le_bytes([46, 24, 12, 1, 0, 0, 0, 0]);
    assert_eq!(range(possible, true), 0xFF00_0C01);
    assert_eq!(range(possible, false), 0x8000_2E01);
    assert_eq!(slow_multiple(0x0008_0838_F301_1900), 0x0C00 + 0x0400);
}

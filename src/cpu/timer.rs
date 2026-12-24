//! A steady tick from the local APIC's timer.

use super::interrupts::{self, read_apic, write_apic};
use super::port;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const TICKS_PER_SECOND: u64 = 100;

/// How fast the power management timer counts, on every PC.
const PM_TIMER_SPEED: u64 = 3_579_545;
/// It has at least this many bits, and starts over when they run out.
const PM_TIMER_MASK: u32 = 0x00FF_FFFF;

const PERIODIC: u32 = 1 << 17;
const DIVIDE_BY_16: u32 = 0b0011;

static TICKS: AtomicU64 = AtomicU64::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Without a timer nothing can take turns on the CPU, or give up on a device.
pub fn is_running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Called by the interrupt handler.
pub fn tick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

/// Time since the timer started.
pub fn milliseconds() -> u64 {
    TICKS.load(Ordering::Relaxed) * 1000 / TICKS_PER_SECOND
}

/// Waits by watching the power management timer, and returns how many of its
/// steps went by. That can be a bit more than asked for.
fn wait_pm_timer(port: u16, steps: u32) -> Result<u32, &'static str> {
    // SAFETY: ACPI says that this port is the timer, and reading it is harmless.
    let read = || unsafe { port::read_u32(port) } & PM_TIMER_MASK;
    let start = read();
    let mut idle = 0;
    let mut last = 0;
    while last < steps {
        let passed = read().wrapping_sub(start) & PM_TIMER_MASK;
        idle = if passed == last { idle + 1 } else { 0 };
        if idle > 100_000 {
            return Err("the power management timer does not run");
        }
        last = passed;
    }
    Ok(last)
}

/// Starts the timer. Nobody says how fast the APIC's timer counts, so measure
/// it against the power management timer first.
///
/// # Safety
/// Must be called once, after `interrupts::init`, with interrupts off.
pub unsafe fn init(pm_timer: Option<u16>) -> Result<(), &'static str> {
    let port = pm_timer.ok_or("there is no power management timer to measure with")?;
    let mut speeds = [0; 3];
    // SAFETY: the caller promises that the local APIC is ready.
    unsafe {
        write_apic(interrupts::TIMER_DIVIDER, DIVIDE_BY_16);
        for speed in &mut speeds {
            write_apic(interrupts::TIMER_START, u32::MAX);
            let before = read_apic(interrupts::TIMER_COUNT);
            let steps = wait_pm_timer(port, PM_TIMER_SPEED as u32 / 50)?;
            let counted = before - read_apic(interrupts::TIMER_COUNT);
            *speed = u64::from(counted) * PM_TIMER_SPEED / u64::from(steps);
        }
        // The firmware can take the CPU away in the middle of a measurement.
        // The middle one of three is still right if that happens once.
        speeds.sort_unstable();
        let period = u32::try_from(speeds[1] / TICKS_PER_SECOND)
            .ok()
            .filter(|&period| period > 0)
            .ok_or("the APIC timer runs at an impossible speed")?;
        write_apic(
            interrupts::TIMER_VECTOR,
            PERIODIC | interrupts::TIMER as u32,
        );
        write_apic(interrupts::TIMER_START, period);
    }
    RUNNING.store(true, Ordering::Relaxed);
    Ok(())
}

/// Checks that ticks arrive, and at the right speed.
pub fn self_test(pm_timer: Option<u16>) {
    let port = pm_timer.expect("test machines have this timer");
    let before = TICKS.load(Ordering::Relaxed);
    wait_pm_timer(port, PM_TIMER_SPEED as u32).expect("the timer runs");
    let ticks = TICKS.load(Ordering::Relaxed) - before;
    assert!(
        ticks.abs_diff(TICKS_PER_SECOND) <= 2,
        "expected {TICKS_PER_SECOND} ticks in a second, but got {ticks}"
    );
}

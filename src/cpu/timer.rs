//! The time, and the timer of each processor's local APIC.
//!
//! While a processor works, its timer ticks steadily, so that others get their turn. It
//! comes earlier if a task wants to go on before that, so nobody has to wait for the
//! next tick. A processor without work only wakes up for that, or a few times a second.

use super::interrupts::{self, read_apic, write_apic};
use super::{port, processors, speed};
use crate::console::log;
use core::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, Ordering};

pub const TICKS_PER_SECOND: u64 = 100;
/// Between two ticks, in microseconds.
const TICK: u64 = 1_000_000 / TICKS_PER_SECOND;
/// The longest sleep, in microseconds. The clock below needs a tick every few seconds.
const LONGEST: u64 = 250_000;
/// Setting the timer to less than this is not worth it.
const SHORTEST: u64 = 50;

/// How fast the power management timer counts, on every PC.
const PM_TIMER_SPEED: u64 = 3_579_545;
/// It has at least this many bits, and starts over when they run out.
const PM_TIMER_MASK: u32 = 0x00FF_FFFF;

const PERIODIC: u32 = 1 << 17;
const DIVIDE_BY_16: u32 = 0b0011;

/// The I/O port of the power management timer, or zero before it is known.
static PORT: AtomicU16 = AtomicU16::new(0);
/// What the power management timer would have counted to if it had more bits.
/// This goes on whenever someone asks for the time, and at least with each tick.
static CLOCK: AtomicU64 = AtomicU64::new(0);
/// The same at the time when the clock started.
static CLOCK_START: AtomicU64 = AtomicU64::new(0);
/// The latest time that anyone has seen, if it comes from `ticks`.
static LATEST: AtomicU64 = AtomicU64::new(0);
/// The number of `ticks` at that time.
static FIRST_TICKS: AtomicU64 = AtomicU64::new(0);
/// What the APIC's timer counts down from for each tick. It has the same speed
/// on all processors. Zero means that the timer does not run.
static PERIOD: AtomicU32 = AtomicU32::new(0);

/// The steps of the clock in one of `ticks`, x 2^32, if those are good enough to tell the
/// time. Reading them is a lot faster than asking the power management timer.
static STEPS_IN_TICK: AtomicU64 = AtomicU64::new(0);

/// Without a timer nothing can take turns on the CPU, or give up on a device.
pub fn is_running() -> bool {
    PERIOD.load(Ordering::Relaxed) != 0
}

/// Called by the interrupt handler, on every processor.
pub fn tick() {
    let processor = processors::this();
    processor.ticks.fetch_add(1, Ordering::Relaxed);
    processor.alarm.store(0, Ordering::Relaxed);
    steps();
    speed::follow();
    // It starts again with the time of the last alarm, which can be very short, and the
    // kernel may still be busy for a while before it sets a new one.
    if processor.is_uneven.swap(false, Ordering::Relaxed) {
        // SAFETY: the timer of this processor has just caused this interrupt.
        unsafe { write_apic(interrupts::TIMER_START, PERIOD.load(Ordering::Relaxed)) };
    }
}

/// Sets the timer of this processor to its next tick, or to `until` if that comes
/// earlier. That is a time in milliseconds. If the processor has nothing to do, it does
/// not need any ticks. This has to run in the kernel.
pub fn set_alarm(until: Option<u64>, is_idle: bool) {
    let period = u64::from(PERIOD.load(Ordering::Relaxed));
    if period == 0 {
        return;
    }
    let now = microseconds();
    // The bar on the first screen moves with the ticks.
    let longest = if is_idle && !log::is_splashing() {
        LONGEST
    } else {
        TICK
    };
    let mut wanted = now + longest;
    if let Some(until) = until {
        let until = until.saturating_mul(1000);
        // One processor is enough for waking up a task.
        if !is_idle || !processors::is_other_awake_at(until) {
            wanted = wanted.min(until.max(now + SHORTEST));
        }
    }
    let alarm = &processors::this().alarm;
    let is_set = alarm.load(Ordering::Relaxed);
    // An early one does no harm, because the next one is chosen after it. Moving it each
    // time could mean that it never comes.
    if is_set > now && is_set <= wanted {
        return;
    }
    alarm.store(wanted, Ordering::Relaxed);
    let count = ((wanted - now) * period / TICK).max(1);
    let is_uneven = &processors::this().is_uneven;
    is_uneven.store(count != period, Ordering::Relaxed);
    // Each processor can only change its own timer.
    // SAFETY: the timer of this processor runs already.
    unsafe { write_apic(interrupts::TIMER_START, count as u32) };
}

fn read_pm_timer(port: u16) -> u32 {
    // SAFETY: ACPI says that this port is the timer, and reading it is harmless.
    unsafe { port::read_u32(port) & PM_TIMER_MASK }
}

/// How often the power management timer has counted since the clock started. All
/// processors see the same timer, and this never goes back on any of them.
fn steps() -> u64 {
    let port = PORT.load(Ordering::Relaxed);
    if port == 0 {
        return 0;
    }
    let factor = STEPS_IN_TICK.load(Ordering::Relaxed);
    if factor != 0 {
        let passed = ticks().saturating_sub(FIRST_TICKS.load(Ordering::Relaxed));
        let now = ((u128::from(passed) * u128::from(factor)) >> 32) as u64;
        // Two processors can be a few ticks apart.
        return now.max(LATEST.fetch_max(now, Ordering::Relaxed));
    }
    let before = CLOCK.load(Ordering::SeqCst);
    let passed = read_pm_timer(port).wrapping_sub(before as u32) & PM_TIMER_MASK;
    let now = before + u64::from(passed);
    now.max(CLOCK.fetch_max(now, Ordering::SeqCst)) - CLOCK_START.load(Ordering::Relaxed)
}

/// Time since the clock started, in parts of a second.
fn time_in(parts: u64) -> u64 {
    let steps = steps();
    steps / PM_TIMER_SPEED * parts + steps % PM_TIMER_SPEED * parts / PM_TIMER_SPEED
}

pub fn milliseconds() -> u64 {
    time_in(1000)
}

pub fn microseconds() -> u64 {
    time_in(1_000_000)
}

/// Counts all the time, and takes almost none to read. The speed depends on the
/// processor.
pub fn ticks() -> u64 {
    // SAFETY: every 64-bit processor can do this.
    unsafe { core::arch::x86_64::_rdtsc() }
}

/// About how many microseconds a number of ticks takes.
pub fn microseconds_of(count: u64) -> u64 {
    // Both clocks have run since the same moment, which says how fast the ticks are.
    let passed = microseconds();
    let all = ticks().saturating_sub(FIRST_TICKS.load(Ordering::Relaxed));
    (u128::from(count) * u128::from(passed) / u128::from(all.max(1))) as u64
}

/// Waits without letting anything else run. Returns whether `done` came true in
/// this number of microseconds.
pub fn wait_until(microseconds: u64, done: impl Fn() -> bool) -> bool {
    let end = self::microseconds() + microseconds;
    while !done() {
        if self::microseconds() > end {
            return done();
        }
        // Reading the timer all the time would slow other processors down.
        for _ in 0..50 {
            core::hint::spin_loop();
        }
    }
    true
}

pub fn wait_exactly(microseconds: u64) {
    wait_until(microseconds, || false);
}

/// Whether `ticks` always go on at the same speed, on all processors together. Newer
/// processors promise that.
fn are_ticks_steady() -> bool {
    use core::arch::x86_64::__cpuid;
    const POWER: u32 = 0x8000_0007;
    __cpuid(0x8000_0000).eax >= POWER && __cpuid(POWER).edx & 1 << 8 != 0
}

/// Waits by watching the power management timer, and returns how many of its
/// steps went by. That can be a bit more than asked for.
fn wait_pm_timer(port: u16, steps: u32) -> Result<u32, &'static str> {
    let start = read_pm_timer(port);
    let mut idle = 0;
    let mut last = 0;
    while last < steps {
        let passed = read_pm_timer(port).wrapping_sub(start) & PM_TIMER_MASK;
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
    let mut factors = [0; 3];
    // SAFETY: the caller promises that the local APIC is ready.
    unsafe {
        write_apic(interrupts::TIMER_DIVIDER, DIVIDE_BY_16);
        for (speed, factor) in speeds.iter_mut().zip(&mut factors) {
            write_apic(interrupts::TIMER_START, u32::MAX);
            let before = read_apic(interrupts::TIMER_COUNT);
            let first = ticks();
            let steps = wait_pm_timer(port, PM_TIMER_SPEED as u32 / 50)?;
            *factor = (u64::from(steps) << 32) / (ticks() - first).max(1);
            let counted = before - read_apic(interrupts::TIMER_COUNT);
            *speed = u64::from(counted) * PM_TIMER_SPEED / u64::from(steps);
        }
        // The firmware can take the CPU away in the middle of a measurement.
        // The middle one of three is still right if that happens once.
        speeds.sort_unstable();
        factors.sort_unstable();
        let period = u32::try_from(speeds[1] / TICKS_PER_SECOND)
            .ok()
            .filter(|&period| period > 0)
            .ok_or("the APIC timer runs at an impossible speed")?;
        let now = read_pm_timer(port).into();
        CLOCK.store(now, Ordering::Relaxed);
        CLOCK_START.store(now, Ordering::Relaxed);
        FIRST_TICKS.store(ticks(), Ordering::Relaxed);
        if are_ticks_steady() {
            STEPS_IN_TICK.store(factors[1], Ordering::Relaxed);
        }
        PORT.store(port, Ordering::Relaxed);
        PERIOD.store(period, Ordering::Relaxed);
        start_here();
    }
    Ok(())
}

/// Starts the timer of this processor. Only the first one has to measure.
///
/// # Safety
/// The local APIC of this processor must be ready.
pub unsafe fn start_here() {
    let period = PERIOD.load(Ordering::Relaxed);
    if period == 0 {
        return;
    }
    // SAFETY: the caller promises that the local APIC is ready.
    unsafe {
        write_apic(interrupts::TIMER_DIVIDER, DIVIDE_BY_16);
        write_apic(
            interrupts::TIMER_VECTOR,
            PERIODIC | interrupts::TIMER as u32,
        );
        write_apic(interrupts::TIMER_START, period);
    }
}

/// Checks that ticks arrive, and at the right speed.
pub fn self_test(pm_timer: Option<u16>) {
    let port = pm_timer.expect("test machines have this timer");
    let ticks = || processors::this().ticks.load(Ordering::Relaxed);
    let before = (ticks(), milliseconds());
    wait_pm_timer(port, PM_TIMER_SPEED as u32).expect("the timer runs");
    let (ticks, time) = (ticks() - before.0, milliseconds() - before.1);
    assert!(
        ticks.abs_diff(TICKS_PER_SECOND) <= 2,
        "expected {TICKS_PER_SECOND} ticks in a second, but got {ticks}"
    );
    assert!((1000..1020).contains(&time), "a second took {time} ms");

    let before = microseconds();
    wait_pm_timer(port, PM_TIMER_SPEED as u32 / 500).expect("the timer runs");
    let passed = microseconds() - before;
    assert!((1900..3000).contains(&passed), "2 ms took {passed} us");
    let mut last = 0;
    for _ in 0..10_000 {
        let now = microseconds();
        assert!(now >= last, "{now} came after {last}");
        last = now;
    }
    let start = microseconds();
    wait_exactly(5000);
    let passed = microseconds() - start;
    assert!((5000..7000).contains(&passed), "5 ms took {passed} us");
    assert!(!wait_until(100, || false) && wait_until(100, || true));
}

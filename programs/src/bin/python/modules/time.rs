//! The clock. The rest of `time` and `datetime` is written in Python.

use crate::running::machine::Machine;
use crate::values::types::Entry;
use crate::values::value::Value;
use core::sync::atomic::{AtomicU64, Ordering};

/// When this program looked at the clock first, in milliseconds: what the clock said,
/// less how long the kernel had been running.
static START: AtomicU64 = AtomicU64::new(0);

/// Milliseconds since the start of 1970. The clock only knows whole seconds, so the
/// kernel's own time says what comes after the point.
fn now() -> u64 {
    if START.load(Ordering::Relaxed) == 0 {
        let start = uno::time().unwrap_or(0) * 1000;
        START.store(
            start.saturating_sub(uno::uptime()).max(1),
            Ordering::Relaxed,
        );
    }
    let own = START.load(Ordering::Relaxed) + uno::uptime();
    // Someone can set the clock while this runs.
    let clock = uno::time().unwrap_or(own / 1000) * 1000;
    if own.abs_diff(clock) > 2000 {
        START.store(
            clock.saturating_sub(uno::uptime()).max(1),
            Ordering::Relaxed,
        );
        return clock;
    }
    own
}

pub const FUNCTIONS: &[Entry] = &[
    ("time", |_, _| Ok((now() as f64 / 1000.0).into())),
    ("time_ns", |_, _| Ok(Value::Int(now() as i64 * 1_000_000))),
    ("uptime", |_, _| Ok((uno::uptime() as f64 / 1000.0).into())),
    ("uptime_ns", |_, _| {
        Ok(Value::Int(uno::uptime() as i64 * 1_000_000))
    }),
    ("sleep", |m: &Machine, g| {
        let [seconds] = g.fixed(m, "sleep", ["seconds"], 1)?;
        let seconds = m.float(&seconds)?;
        if seconds < 0.0 {
            return Err(m.value_error("sleep length must be non-negative"));
        }
        m.flush();
        let end = uno::uptime() + (seconds * 1000.0) as u64;
        // In short steps, so that Ctrl+C still works.
        loop {
            let left = end.saturating_sub(uno::uptime());
            if left == 0 {
                return Ok(Value::None);
            }
            uno::sleep(left.min(50));
            m.look_for_stop_now()?;
        }
    }),
];

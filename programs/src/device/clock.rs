//! The time, and waiting.

use crate::{Error, abi, call};

/// How long the kernel has been running, in milliseconds.
pub fn uptime() -> u64 {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::UPTIME, [0; 4]) }.unwrap_or(0)
}

/// The time on the device's clock, in seconds since the start of 1970. The
/// device does not say which time zone that is in.
pub fn time() -> Result<u64, Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::TIME, [0; 4]) }
}

pub fn sleep(milliseconds: u64) {
    // SAFETY: this takes no addresses.
    let _ = unsafe { call(abi::SLEEP, [milliseconds, 0, 0, 0]) };
}

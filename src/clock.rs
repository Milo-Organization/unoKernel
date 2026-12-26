//! The time of day. Devices do not say which time zone their clock is in, so
//! someone can set how far it is off. That is kept in a file on the unoKernel
//! partition, in minutes.

use crate::abi::{Error, MOST_CLOCK_SHIFT};
use crate::boot::firmware::{self, Time};
use crate::storage::unofs::{self, Path};
use core::sync::atomic::{AtomicI32, Ordering};

const FILE: &str = "/clock.txt";

/// In minutes, to add to the clock of the device.
static SHIFT: AtomicI32 = AtomicI32::new(0);

/// Seconds since the start of 1970.
pub fn seconds() -> Option<u64> {
    let seconds = firmware::time()?.seconds()?;
    seconds.checked_add_signed(i64::from(shift()) * 60)
}

pub fn time() -> Option<Time> {
    seconds().map(Time::from_seconds)
}

pub fn shift() -> i32 {
    SHIFT.load(Ordering::Relaxed)
}

/// Counts from now on, even if it cannot be saved.
pub fn set_shift(minutes: i32) -> Result<(), Error> {
    if minutes.abs() > MOST_CLOCK_SHIFT {
        return Err(Error::BadArgument);
    }
    SHIFT.store(minutes, Ordering::Relaxed);
    let data = format(minutes);
    let path = Path::TOP.join(FILE)?;
    unofs::replace(&path, data.len() as u64, &mut unofs::from_slice(&data))
}

/// A sign, four digits and the end of the line.
fn format(minutes: i32) -> [u8; 6] {
    let digit = |unit: u32| b'0' + (minutes.unsigned_abs() / unit % 10) as u8;
    let sign = if minutes < 0 { b'-' } else { b'+' };
    [sign, digit(1000), digit(100), digit(10), digit(1), b'\n']
}

/// Someone can change the file, so what makes no sense counts as zero.
fn parse(data: &[u8]) -> i32 {
    let text = str::from_utf8(data).unwrap_or("");
    let minutes = text.trim().parse().unwrap_or(0);
    if (-MOST_CLOCK_SHIFT..=MOST_CLOCK_SHIFT).contains(&minutes) {
        minutes
    } else {
        0
    }
}

/// Reads the file. Needs unoFS.
pub fn init() {
    let mut buffer = [0; 16];
    let count = Path::TOP
        .join(FILE)
        .and_then(|path| unofs::read(&path, 0, &mut buffer))
        .unwrap_or(0);
    SHIFT.store(parse(&buffer[..count]), Ordering::Relaxed);
}

pub fn self_test() {
    assert_eq!(parse(b"-360\r\n"), -360);
    for minutes in [0, 1, -1, 345, -MOST_CLOCK_SHIFT, MOST_CLOCK_SHIFT] {
        assert_eq!(parse(&format(minutes)), minutes);
    }
    assert_eq!(parse(b""), 0);
    assert_eq!(parse(b"soon"), 0);
    assert_eq!(parse(b"99999"), 0);
    for seconds in [0, 951_782_400, 1_798_113_600, 4_107_542_399] {
        assert_eq!(Time::from_seconds(seconds).seconds(), Some(seconds));
    }
}

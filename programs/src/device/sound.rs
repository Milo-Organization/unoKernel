//! Plays sound, and changes how loud it is.

use crate::{Error, abi, call};

/// How many samples there are in a second.
pub const RATE: u32 = 48_000;
/// For the left and the right speaker.
pub type Sample = [i16; 2];

/// Plays samples after everything that this thread has played before, and together
/// with those of all others.
/// Returns when all of them are on their way, but not heard yet.
pub fn play(samples: &[Sample]) -> Result<(), Error> {
    let arguments = [samples.as_ptr() as u64, samples.len() as u64, 0, 0];
    // SAFETY: the kernel only reads the samples.
    unsafe { call(abi::PLAY, arguments) }.map(|_| ())
}

/// How many samples from this thread are on their way, but not played yet. Someone
/// who plays something long can use this to stay just a bit ahead.
pub fn waiting() -> Result<usize, Error> {
    // SAFETY: there are no samples to read.
    unsafe { call(abi::PLAY, [0; 4]) }.map(|count| count as usize)
}

/// How loud everything is, up to 100.
pub fn volume() -> Result<u8, Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::VOLUME, [abi::FOREVER, 0, 0, 0]) }.map(|volume| volume as u8)
}

pub fn set_volume(volume: u8) -> Result<(), Error> {
    // SAFETY: as above.
    unsafe { call(abi::VOLUME, [volume.into(), 0, 0, 0]) }.map(|_| ())
}

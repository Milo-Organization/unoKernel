//! Wi-Fi networks. The names can be any 32 bytes, but most are text.

pub use crate::abi::WifiInfo;
use crate::{Error, abi, call};

fn describe(place: u64) -> Result<WifiInfo, Error> {
    let mut info = WifiInfo::EMPTY;
    // SAFETY: the kernel fills this in.
    unsafe { call(abi::WIFI, [place, &raw mut info as u64, 0, 0]) }?;
    Ok(info)
}

/// The network that the device is in or joins.
pub fn current() -> Result<WifiInfo, Error> {
    describe(0)
}

/// All networks in reach, with the best one first.
pub fn networks() -> impl Iterator<Item = WifiInfo> {
    (1..).map_while(|place| describe(place).ok())
}

/// Starts to join a network. Without a password, this uses the saved one, or
/// none. Look at `current` until it is clear whether it worked.
pub fn join(name: &[u8], password: &str) -> Result<(), Error> {
    let arguments = [
        name.as_ptr() as u64,
        name.len() as u64,
        password.as_ptr() as u64,
        password.len() as u64,
    ];
    // SAFETY: the kernel only reads these.
    unsafe { call(abi::JOIN_WIFI, arguments) }.map(|_| ())
}

fn change(action: u64, name: &[u8]) -> Result<(), Error> {
    let arguments = [action, name.as_ptr() as u64, name.len() as u64, 0];
    // SAFETY: as above.
    unsafe { call(abi::CHANGE_WIFI, arguments) }.map(|_| ())
}

pub fn leave() -> Result<(), Error> {
    change(0, &[])
}

/// Joins the current network by itself from now on.
pub fn remember() -> Result<(), Error> {
    change(1, &[])
}

pub fn forget(name: &[u8]) -> Result<(), Error> {
    change(2, name)
}

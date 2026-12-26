//! Asks the program that connects this device to a Tailscale network, which runs in
//! the background, and turns it on or off.

use crate::device::channels::Channel;
use crate::device::{system, users};
use crate::{Error, sleep};

/// Where that program listens, and its name.
pub const NAME: &str = "tailscale";

/// How much an answer can be, for networks with some hundred devices.
pub const MAX_ANSWER: usize = 32 * 1024;

/// Sends one line, like "status", "up" or "down", and returns the lines of the
/// answer. Fails with `NotFound` if the program does not run. `timeout` is in
/// milliseconds.
pub fn ask<'a>(command: &str, buffer: &'a mut [u8], timeout: u64) -> Result<&'a str, Error> {
    let channel = Channel::join(NAME)?;
    channel.send(command.as_bytes())?;
    channel.send(b"\n")?;
    let mut length = 0;
    while length < buffer.len() {
        match channel.receive(&mut buffer[length..], timeout)? {
            0 => break,
            count => length += count,
        }
    }
    let answer = &buffer[..length];
    // A long list can end in the middle of a character.
    str::from_utf8(answer)
        .or_else(|error| str::from_utf8(&answer[..error.valid_up_to()]).map_err(|_| Error::Damaged))
}

/// Starts the program in the background, now and with the device, if it does not run
/// yet. That asks for root.
pub fn start() -> Result<(), Error> {
    let is_there = || Channel::join(NAME).is_ok();
    if is_there() {
        return Ok(());
    }
    users::sudo("run Tailscale in the background")?;
    system::keep_running(NAME, "run")?;
    for _ in 0..50 {
        sleep(100);
        if is_there() {
            return Ok(());
        }
    }
    Err(Error::TimedOut)
}

/// The value in the line of a status that starts with this name, or nothing.
///
/// There can be a "state" (off, connecting, sign-in or on), a "problem", the "link"
/// for signing in, and the "address", "name", "network", "user" and "relay".
pub fn field<'a>(status: &'a str, name: &str) -> &'a str {
    let mut lines = status.lines();
    let value = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(' '));
    value.unwrap_or("")
}

/// Another device in the network.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Device<'a> {
    pub address: &'a str,
    pub is_online: bool,
    pub name: &'a str,
    /// What runs on it, or nothing if that is not known.
    pub system: &'a str,
    /// How packets reach it right now, like "direct", or nothing without any.
    pub way: &'a str,
}

/// All other devices in a status.
pub fn devices(status: &str) -> impl Iterator<Item = Device<'_>> {
    status.lines().filter_map(|line| {
        let mut parts = line.strip_prefix("device ")?.splitn(5, ' ');
        let mut part = || parts.next().map(|part| if part == "-" { "" } else { part });
        Some(Device {
            address: part()?,
            is_online: part()? == "online",
            name: part()?,
            system: part()?,
            way: part()?,
        })
    })
}

//! Commands for the network.

use crate::abi::Error;
use crate::input::keyboard::{self, Key};
use crate::{cpu, network, println};
use core::net::Ipv4Addr;

pub(super) fn look_up(name: &str) {
    if name.is_empty() {
        println!("which name? for example \"lookup example.com\"");
        return;
    }
    let start = cpu::timer::microseconds();
    if let Some(address) = address_of(name) {
        let time = cpu::timer::microseconds() - start;
        println!(
            "{name} has the address {address}, found in {}.{:03} ms",
            time / 1000,
            time % 1000
        );
    }
}

/// Finds the address of a name, or says why that does not work.
pub(super) fn address_of(name: &str) -> Option<Ipv4Addr> {
    match network::look_up(name) {
        Ok(address) => return Some(address),
        Err(Error::NotFound) => println!("there is no \"{name}\""),
        Err(Error::DeviceFailed) => println!("the name server cannot find \"{name}\""),
        Err(error) => println!("cannot find \"{name}\": {error}"),
    }
    None
}

pub(super) fn ping(name: &str) {
    const ROUNDS: usize = 4;
    const TIMEOUT: u64 = 2000;

    if name.is_empty() {
        println!("which address? try \"network\" for the one of the router");
        return;
    }
    let Some(address) = address_of(name) else {
        return;
    };
    for round in 0..ROUNDS {
        if round > 0 {
            let until = Some(cpu::timer::milliseconds() + 500);
            if keyboard::read_key(until) == Some(Key::Stop) {
                return;
            }
        }
        match network::ping(address, TIMEOUT) {
            Ok(time) => println!(
                "answer from {address} after {}.{:03} ms",
                time / 1000,
                time % 1000
            ),
            Err(Error::TimedOut) => println!("no answer from {address}"),
            Err(error) => {
                println!("cannot reach {address}: {error}");
                return;
            }
        }
    }
}

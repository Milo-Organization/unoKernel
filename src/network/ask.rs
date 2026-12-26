//! What programs and the prompt want to know: ping, and addresses of names.

use super::packet::{ICMP, Packet, checksum};
use super::{Config, ECHO_ID, Echo, Lookup, Network, dns, lock};
use crate::abi::Error;
use crate::cpu::timer;
use crate::println;
use crate::process::task;
use core::net::Ipv4Addr;

/// Looks for packets while waiting.
pub(super) fn wait_until(until: u64, mut done: impl FnMut(&mut Network) -> bool) -> bool {
    let mut check = || {
        let mut network = lock();
        network.update();
        done(&mut network)
    };
    // Most answers come within a few milliseconds, and the timer is not exact
    // enough to measure that.
    let now = timer::milliseconds();
    let short = until.saturating_sub(now).min(20);
    task::poll_for(short, &mut check) || task::wait_for(Some(until), check)
}

pub(super) fn why_not() -> Error {
    if task::is_stopping() {
        Error::Stopping
    } else {
        Error::TimedOut
    }
}

/// Waits until there is an address to use.
pub(super) fn wait_for_config(until: u64) -> Result<Config, Error> {
    if lock().cards.all().next().is_none() {
        return Err(Error::NoDevice);
    }
    let mut config = None;
    wait_until(until, |network| {
        config = network.config;
        config.is_some()
    });
    config.ok_or(Error::NoNetwork)
}

/// Asks another device to answer. Returns how long that took, in microseconds.
pub fn ping(to: Ipv4Addr, timeout: u64) -> Result<u64, Error> {
    if to.is_loopback() {
        return Ok(0);
    }
    if to.is_unspecified() || to.is_multicast() || to.is_broadcast() {
        return Err(Error::BadArgument);
    }
    let until = timer::milliseconds().saturating_add(timeout.min(60_000));
    wait_for_config(until)?;
    let (place, start) = {
        let mut network = lock();
        if network.is_own(to) {
            return Ok(0);
        }
        let own = network.own_address_for(to)?;
        let place = network.echoes.iter().position(Option::is_none);
        let place = place.ok_or(Error::TooManyTasks)?;
        let number = network.new_number();
        network.echoes[place] = Some(Echo {
            to,
            number,
            answered: None,
        });
        let mut content = [0; 40];
        content[0] = 8;
        content[4..6].copy_from_slice(&ECHO_ID.to_be_bytes());
        content[6..8].copy_from_slice(&number.to_be_bytes());
        content[8..].copy_from_slice(b"unoKernel says hello to everyone");
        let sum = checksum([&content]);
        content[2..4].copy_from_slice(&sum.to_be_bytes());
        let from = (network.card.unwrap_or_default(), own);
        let start = timer::microseconds();
        if let Err(error) = network.send_ip(to, Packet::ip(from, to, ICMP, &content)) {
            network.echoes[place] = None;
            return Err(error);
        }
        (place, start)
    };
    let mut answered = None;
    wait_until(until, |network| {
        answered = network.echoes[place].and_then(|echo| echo.answered);
        answered.is_some()
    });
    lock().echoes[place] = None;
    answered
        .map(|answered| answered - start)
        .ok_or_else(why_not)
}

/// Finds the address of a name. Addresses written as text work as well.
pub fn look_up(name: &str) -> Result<Ipv4Addr, Error> {
    const TRIES: usize = 4;

    if let Ok(address) = name.parse() {
        return Ok(address);
    }
    let mut question = dns::Question::new(name).ok_or(Error::BadArgument)?;
    if name.trim_end_matches('.').eq_ignore_ascii_case("localhost") {
        return Ok(Ipv4Addr::LOCALHOST);
    }
    let config = wait_for_config(timer::milliseconds() + 5000)?;
    let now = timer::milliseconds();
    if let Some(address) = lock().known_names.find(&question, now) {
        return Ok(address);
    }
    let tunnel = lock().sockets.tunnel().filter(|tunnel| tunnel.knows(name));
    if let Some(tunnel) = tunnel {
        let answer;
        (answer, question) = ask_server(question, tunnel.name_server, tunnel.address)?;
        // Others may know names without a dot as well.
        if answer.is_ok() || name.trim_end_matches('.').contains('.') {
            return answer.map(|answer| answer.address);
        }
    }
    if config.name_servers == [None; 2] {
        return Err(Error::NoNetwork);
    }
    let mut result = Err(Error::TimedOut);
    // If the first server does not answer, the second one may know more.
    let servers = config.name_servers.into_iter().flatten();
    for server in servers.cycle().take(TRIES) {
        let answer;
        (answer, question) = ask_server(question, server, config.address)?;
        match answer {
            Ok(answer) => {
                let now = timer::milliseconds();
                lock().known_names.add(question, answer, now);
                return Ok(answer.address);
            }
            // Nobody else knows more about this either.
            Err(Error::NotFound | Error::Stopping | Error::NoNetwork) => {
                return answer.map(|answer| answer.address);
            }
            Err(error) => result = Err(error),
        }
    }
    result
}

pub(super) type Asked = (Result<dns::Answer, Error>, dns::Question);

/// Asks one server once, and gives the question back.
pub(super) fn ask_server(
    mut question: dns::Question,
    server: Ipv4Addr,
    own: Ipv4Addr,
) -> Result<Asked, Error> {
    const PATIENCE: u64 = 1500;

    let place = {
        let mut network = lock();
        // Guessing both of these is what someone would have to do to lie to us.
        let random = network.random();
        question.set_number(random as u16);
        let port = 0xC000 | (random >> 16) as u16;
        let place = network.lookups.iter().position(Option::is_none);
        let place = place.ok_or(Error::TooManyTasks)?;
        let from = (network.card.unwrap_or_default(), own);
        let packet = Packet::udp(from, server, (port, dns::PORT), question.as_slice());
        network.lookups[place] = Some(Lookup {
            server,
            port,
            question,
            answer: None,
        });
        if let Err(error) = network.send_ip(server, packet) {
            network.lookups[place] = None;
            return Err(error);
        }
        place
    };
    let mut answer = None;
    wait_until(timer::milliseconds() + PATIENCE, |network| {
        let lookup = network.lookups[place].as_ref();
        answer = lookup.and_then(|lookup| lookup.answer);
        answer.is_some()
    });
    let lookup = lock().lookups[place].take();
    let lookup = lookup.expect("nobody else takes it");
    Ok((answer.unwrap_or_else(|| Err(why_not())), lookup.question))
}

/// The address of this device.
pub fn own_address() -> Result<Ipv4Addr, Error> {
    let network = lock();
    if network.cards.all().next().is_none() {
        return Err(Error::NoDevice);
    }
    network
        .config
        .map(|config| config.address)
        .ok_or(Error::NoNetwork)
}

/// Shows the cards, and the addresses.
pub fn print_all() {
    let network = lock();
    if network.cards.all().next().is_none() {
        println!("no network cards");
        return;
    }
    for card in network.cards.all() {
        let [a, b, c, d, e, f] = card.address();
        let state = match card.is_connected() {
            _ if Some(card.address()) == network.card => "in use",
            true => "connected",
            false => "not connected",
        };
        println!(
            "  {}  {a:02x}:{b:02x}:{c:02x}:{d:02x}:{e:02x}:{f:02x}  {state}",
            card.name()
        );
    }
    let Some(config) = network.config else {
        println!("  no address yet");
        return;
    };
    println!(
        "  address      {}/{}",
        config.address,
        config.mask.to_bits().leading_ones()
    );
    if let Some(router) = config.router {
        println!("  router       {router}");
    }
    for name_server in config.name_servers.iter().flatten() {
        println!("  name server  {name_server}");
    }
    if let Some(tunnel) = network.sockets.tunnel() {
        let length = tunnel.mask.to_bits().leading_ones();
        println!("  tunnel       {}/{length}", tunnel.address);
    }
}

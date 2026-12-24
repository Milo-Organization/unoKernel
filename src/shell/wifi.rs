//! The command `wifi`, which shows, joins, and forgets networks.

use super::Line;
use crate::cpu::timer;
use crate::input::keyboard::{self, Key};
use crate::network::wifi::{
    self, MAX_NETWORKS, Name, Network, Problem, Security, State, Step, Wanted, saved,
};
use crate::util::sync::SpinLock;
use crate::{print, println};
use core::fmt;

/// The names that someone saw last, because they can be typed as a number.
static SHOWN: SpinLock<[Option<Name>; MAX_NETWORKS]> = SpinLock::new([None; MAX_NETWORKS]);

pub fn run(line: &str) {
    let (action, name) = line.split_once(' ').unwrap_or((line, ""));
    let name = name.trim();
    match action {
        "" => show(),
        "join" | "forget" if name.is_empty() => {
            println!("which network? its number or name from \"wifi\", like \"wifi {action} 1\"");
        }
        "join" => with_name(name, join),
        "forget" => with_name(name, forget),
        "leave" => {
            wifi::leave();
            println!("not in a network any more, until \"wifi join\" or the next start");
        }
        "restart" => match wifi::restart() {
            Ok(()) => println!("the card started again"),
            Err(problem) => println!("{problem}"),
        },
        _ => println!("try wifi, wifi join, wifi leave, wifi forget, or wifi restart"),
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::NotFound => "the network is not in reach",
            Self::Refused => "the network does not let this device in",
            Self::NoAnswer => "the network does not answer",
            Self::WrongPassword => "the password is wrong",
            Self::Unsupported => "the network has another kind of security than expected",
        })
    }
}

fn show() {
    let State {
        step,
        network,
        problem,
        networks,
    } = match wifi::state() {
        Ok(state) => state,
        Err(problem) => {
            println!("{problem}");
            return;
        }
    };
    let name = network.map(|network| network.name.to_text());
    match (step, name) {
        (Step::Connected, Some(name)) => println!("connected to {name}"),
        (_, Some(name)) => println!("joining {name}"),
        _ => match problem {
            Some(problem) => println!("not connected: {problem}"),
            None => println!("not connected"),
        },
    }
    if networks[0].is_none() {
        println!("  no networks yet, a search takes a few seconds");
    }
    for (number, network) in (1..).zip(networks.iter().flatten()) {
        let security = match network.security {
            Security::None => "open",
            Security::Password => "password",
            Security::Unknown => "not supported",
        };
        println!(
            "  {number:>2}  {:>4} dBm  channel {:<3}  {security:<13}  {}",
            network.signal,
            network.channel,
            network.name.to_text()
        );
    }
    *SHOWN.lock() = networks.map(|network| network.map(|network| network.name));
}

/// Finds out which network someone means. A name counts before a number.
fn with_name(text: &str, action: fn(Name, Option<Network>)) {
    let networks = match wifi::state() {
        Ok(state) => state.networks,
        Err(problem) => {
            println!("{problem}");
            return;
        }
    };
    let find = |name| networks.iter().flatten().find(|n| n.name == name).copied();
    let typed = Name::new(text.as_bytes());
    let number = text.parse::<usize>().ok();
    let shown = number.and_then(|n| *SHOWN.lock().get(n.checked_sub(1)?)?);
    let is_known = |name: &Name| find(*name).is_some() || saved::find(name).is_some();
    match typed.filter(is_known).or(shown).or(typed) {
        Some(name) => action(name, find(name)),
        None => println!("names of networks are never that long"),
    }
}

fn forget(name: Name, _: Option<Network>) {
    match saved::forget(&name) {
        Ok(true) => {
            wifi::use_saved();
            println!("forgot {}", name.to_text());
        }
        Ok(false) => println!("{} was not saved", name.to_text()),
        Err(error) => println!("this did not work: {error}"),
    }
}

fn join(name: Name, found: Option<Network>) {
    let security = found.map(|network| network.security);
    let known = saved::find(&name);
    // What is saved may be about another network with the same name.
    let is_usable = |known: &Wanted| security.is_none_or(|s| s == known.security());
    let network = match (security, known.filter(is_usable)) {
        (Some(Security::Unknown), _) => {
            println!("this network has a kind of security that is not supported");
            println!("WPA2 with a password works, and networks without one");
            return;
        }
        (_, Some(known)) => Some(known),
        (Some(Security::None), None) => Wanted::new(name.as_slice(), ""),
        (_, None) => ask_for_password(&name),
    };
    let Some(network) = network else {
        println!("passwords have from 8 to 63 characters");
        return;
    };
    print!("joining {}, Ctrl+C stops that ", name.to_text());
    wifi::join(network);
    match wait() {
        Ok(()) => {
            println!("\nconnected, \"network\" shows the address in a moment");
            if let Err(error) = saved::add(network) {
                println!("this device will not remember the network: {error}");
            }
        }
        Err(problem) => {
            println!("\nthis did not work: {problem}");
            if known == Some(network) {
                println!("to use another password, type \"wifi forget\" first");
            }
            // Go back to what worked before.
            wifi::use_saved();
        }
    }
}

fn ask_for_password(name: &Name) -> Option<Wanted> {
    print!("password of {}: ", name.to_text());
    let mut line = Line::new();
    line.is_secret = true;
    line.read();
    Wanted::new(name.as_slice(), line.as_str())
}

/// Waits until we are in the network, or until it is clear that this will not
/// happen.
fn wait() -> Result<(), Failure> {
    const PATIENCE: u64 = 30_000;

    let end = timer::milliseconds() + PATIENCE;
    loop {
        let state = wifi::state().map_err(Failure::Card)?;
        let is_late = timer::milliseconds() > end;
        match state.problem {
            _ if state.step == Step::Connected => return Ok(()),
            Some(problem @ (Problem::WrongPassword | Problem::Unsupported)) => {
                return Err(Failure::Network(problem));
            }
            problem if is_late => {
                let problem = problem.unwrap_or(Problem::NoAnswer);
                return Err(Failure::Network(problem));
            }
            _ => {}
        }
        if keyboard::read_key(Some(timer::milliseconds() + 500)) == Some(Key::Stop) {
            return Err(Failure::Stopped);
        }
        print!(".");
    }
}

enum Failure {
    Card(&'static str),
    Network(Problem),
    Stopped,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Card(problem) => f.write_str(problem),
            Self::Network(problem) => problem.fmt(f),
            Self::Stopped => f.write_str("you stopped it"),
        }
    }
}

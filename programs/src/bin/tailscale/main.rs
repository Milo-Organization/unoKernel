//! Connects this device to a Tailscale network, where all devices of a person or a
//! group can reach each other, wherever they are. This is no copy of Tailscale's own
//! program, but it talks to the same servers and devices.
//!
//! A part of it runs in the background with root. The rest is for people, who can turn
//! that on and off.

#![no_std]
#![no_main]

extern crate alloc;

use crate::local::names;
use crate::local::saved;
use crate::local::service;
use crate::server::control_stream;
use crate::server::http;
use crate::server::json;
use crate::server::map;
use crate::tunnel::disco;
use crate::tunnel::filter;
use crate::tunnel::wireguard;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use uno::qr_code::QrCode;
use uno::tailscale::{self, devices, field};
use uno::{Error, println, system, users};

uno::program!(main);

#[global_allocator]
static HEAP: uno::Heap = uno::Heap::new();

const HELP: &str = "tailscale connects this device to your Tailscale network.

  tailscale             show the devices in the network
  tailscale up          turn it on, and sign in if necessary
  tailscale down        turn it off
  tailscale sign-out    leave the network
  tailscale server ...  use another control server, with the link to it
  tailscale remove      stop the part in the background as well

Other devices have names, like in \"ping laptop\".";

fn main(argument: &str) {
    let (word, rest) = argument.trim().split_once(' ').unwrap_or((argument, ""));
    let result = match word {
        "" | "status" => show_status(),
        "up" => turn_on(),
        "down" => tell("down").map(|_| println!("Tailscale is off.")),
        "sign-out" => tell_as_root("sign-out", "sign out from Tailscale", "")
            .map(|()| println!("This device has left the network.")),
        "server" if !rest.is_empty() => {
            tell_as_root("server", "use another server for Tailscale", rest.trim())
                .map(|()| println!("Type \"tailscale up\" to sign in there."))
        }
        "remove" => users::sudo("stop Tailscale")
            .and_then(|()| system::stop_keeping("tailscale"))
            .map_err(|error| format!("{error}")),
        "run" => run(),
        "test" => {
            test();
            Ok(())
        }
        _ => {
            println!("{HELP}");
            Ok(())
        }
    };
    if let Err(problem) = result {
        println!("{problem}");
        uno::exit(1);
    }
}

fn run() -> Result<(), String> {
    if !users::who().has_root {
        return Err("this is the part that runs in the background with root".into());
    }
    service::run().map_err(|error| match error {
        Error::AlreadyInUse => "it runs already".into(),
        error => format!("{error}"),
    })
}

fn test() {
    json::self_test();
    control_stream::self_test();
    http::self_test();
    filter::self_test();
    wireguard::self_test();
    disco::self_test();
    names::self_test();
    map::self_test();
    println!("everything is fine");
}

fn tell(command: &str) -> Result<String, String> {
    let mut buffer = vec![0; tailscale::MAX_ANSWER];
    // Signing out can take a while.
    let answer = tailscale::ask(command, &mut buffer, 10_000);
    answer.map(Into::into).map_err(|error| match error {
        Error::NotFound => "Tailscale is off. Type \"tailscale up\" to turn it on.".into(),
        error => format!("{error}"),
    })
}

/// Tells it something that only root may do.
fn tell_as_root(command: &str, reason: &str, rest: &str) -> Result<(), String> {
    users::sudo(reason).map_err(|error| format!("{error}"))?;
    tailscale::start().map_err(|error| format!("{error}"))?;
    let proof = saved::read_proof().ok_or("the file with the keys is missing")?;
    match tell(&format!("{command} {proof} {rest}"))?.trim() {
        "ok" => Ok(()),
        problem => Err(problem.into()),
    }
}

fn turn_on() -> Result<(), String> {
    tailscale::start().map_err(|error| format!("{error}"))?;
    tell("up")?;
    let (mut last_link, mut last_problem) = (String::new(), String::new());
    loop {
        let status = tell("status")?;
        let (link, problem) = (field(&status, "link"), field(&status, "problem"));
        if problem != last_problem {
            last_problem = problem.into();
            if !problem.is_empty() {
                println!("{problem}");
            }
        }
        match field(&status, "state") {
            "on" => {
                println!("This device is {} now.\n", field(&status, "address"));
                return show_status();
            }
            "off" => return Err("someone has turned it off again".into()),
            _ if !link.is_empty() && link != last_link => {
                last_link = link.into();
                show_link(link);
            }
            _ => {}
        }
        uno::sleep(300);
    }
}

fn show_link(link: &str) {
    println!("To sign in, open this link on any device, or scan it with a phone:\n");
    println!("  {link}\n");
    if let Some(code) = QrCode::new(link.as_bytes()) {
        println!("{code}");
    }
}

fn show_status() -> Result<(), String> {
    let status = tell("status")?;
    let problem = field(&status, "problem");
    match field(&status, "state") {
        "on" => {}
        "off" => {
            println!("Tailscale is off. Type \"tailscale up\" to turn it on.");
            return Ok(());
        }
        "sign-in" => {
            show_link(field(&status, "link"));
            return Ok(());
        }
        _ => {
            println!("Connecting...");
            if !problem.is_empty() {
                println!("{problem}");
            }
            return Ok(());
        }
    }
    let (user, network) = (field(&status, "user"), field(&status, "network"));
    println!("{user} in {network}");
    if !problem.is_empty() {
        println!("{problem}");
    }
    println!();
    println!(
        "{:<16}{:<24}this device",
        field(&status, "address"),
        field(&status, "name")
    );
    for device in devices(&status) {
        let state = match (device.way, device.is_online) {
            ("", true) => "online",
            ("", false) => "offline",
            (way, _) => way,
        };
        let (address, name, system) = (device.address, device.name, device.system);
        println!("{address:<16}{name:<24}{system:<12}{state}");
    }
    Ok(())
}

mod local;
mod server;
mod tunnel;

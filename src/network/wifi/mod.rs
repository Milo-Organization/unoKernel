//! Wi-Fi: finds networks, joins one, and remembers which ones to use.
//!
//! Only the driver, `crate::drivers::network::ax200`, depends on the card. The
//! kernel uses one card at a time.

mod access_point;
mod frame;
mod keys;
pub mod saved;
mod station;

use crate::cpu::timer;
use crate::drivers::network::{FRAME_CAPACITY, HardwareAddress, Radio, ax200};
use crate::drivers::pci;
use crate::println;
use crate::util::random;
use crate::util::sync::SpinLock;
use station::Station;
pub use station::{MAX_NETWORKS, MAX_WANTED, Name, Network, Problem, Security, Step, Wanted};

/// The network has its own lock, and may lock this one as well. It must not
/// happen the other way around.
static STATION: SpinLock<Option<Station<ax200::Card>>> = SpinLock::new(None);

/// Why there is no card, if that is so.
static PROBLEM: SpinLock<&str> = SpinLock::new("there is no Wi-Fi card that this kernel knows");

/// Finds the card and turns it on. Its firmware is a file on the boot disk.
///
/// # Safety
/// Must be called once, with tasks and the timer running.
pub unsafe fn init(firmware: Option<&[u8]>) {
    let Some(device) = pci::devices().find(ax200::is_supported) else {
        return;
    };
    let result = match firmware {
        // SAFETY: this runs once, and no other driver uses this kind of device.
        Some(firmware) => unsafe { ax200::Card::open(&device, firmware) },
        None => {
            Err("the Wi-Fi card needs the file firmware/iwlwifi-cc-a0-77.ucode on the boot disk")
        }
    };
    match result {
        Ok(card) => {
            let station = Station::new(card, random_key());
            // The card may need a moment, and others can use the lock until then.
            let _ = start(station);
        }
        Err(problem) => {
            println!("wi-fi: {problem}");
            *PROBLEM.lock() = problem;
        }
    }
}

fn random_key() -> [u8; 32] {
    let mut key = [0; 32];
    random::fill(&mut key);
    key
}

/// Turns the card on, and joins one of the saved networks.
fn start(mut station: Station<ax200::Card>) -> Result<(), &'static str> {
    *PROBLEM.lock() = "the Wi-Fi card is starting";
    station.radio.leave();
    let result = station.radio.start();
    match result {
        Ok(()) => {
            println!("wi-fi: ready");
            station.use_networks(saved::load());
        }
        Err(problem) => println!("wi-fi: the card does not work: {problem}"),
    }
    *STATION.lock() = Some(station);
    result
}

/// Turns the card off and on again, for when it does not work any more.
pub fn restart() -> Result<(), &'static str> {
    let station = STATION.lock().take();
    match station {
        Some(station) => start(station),
        None => Err(*PROBLEM.lock()),
    }
}

/// Does what is due. The packets of a card that nobody uses have to go
/// somewhere as well, because that is how we find networks.
pub fn update(is_in_use: bool) {
    let now = timer::milliseconds();
    let mut station = STATION.lock();
    let Some(station) = &mut *station else {
        return;
    };
    if !is_in_use {
        let mut buffer = [0; FRAME_CAPACITY];
        for _ in 0..64 {
            if station.receive(&mut buffer, now).is_none() {
                break;
            }
        }
    }
    station.update(now);
}

/// Stands for the card in the list of all network cards.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Adapter {
    pub address: HardwareAddress,
}

/// The card, as long as it works.
pub fn adapter() -> Option<Adapter> {
    let station = STATION.lock();
    let radio = &station.as_ref()?.radio;
    radio.problem().is_none().then(|| Adapter {
        address: radio.address(),
    })
}

pub fn is_connected() -> bool {
    STATION.lock().as_ref().is_some_and(Station::is_connected)
}

/// Sends an Ethernet packet.
pub fn send(packet: &[u8]) -> bool {
    let mut station = STATION.lock();
    station.as_mut().is_some_and(|station| station.send(packet))
}

pub fn receive(buffer: &mut [u8; FRAME_CAPACITY]) -> Option<usize> {
    let mut station = STATION.lock();
    station.as_mut()?.receive(buffer, timer::milliseconds())
}

/// What to show to someone.
pub struct State {
    pub step: Step,
    /// The network that we join, or are in.
    pub network: Option<Network>,
    pub problem: Option<Problem>,
    /// Every name only once, with the best access point, and the best one first.
    pub networks: [Option<Network>; MAX_NETWORKS],
}

/// How things are, or why the card does not work.
pub fn state() -> Result<State, &'static str> {
    let station = STATION.lock();
    let Some(station) = &*station else {
        return Err(*PROBLEM.lock());
    };
    if let Some(problem) = station.radio.problem() {
        return Err(problem);
    }
    Ok(State {
        step: station.step,
        network: station.current,
        problem: station.problem,
        networks: best_networks(&station.networks),
    })
}

fn best_networks(all: &[Option<Network>; MAX_NETWORKS]) -> [Option<Network>; MAX_NETWORKS] {
    let mut networks = *all;
    networks.sort_unstable_by_key(|network| match network {
        Some(network) => -i32::from(network.signal),
        None => i32::MAX,
    });
    for place in 1..MAX_NETWORKS {
        let (better, rest) = networks.split_at_mut(place);
        rest[0].take_if(|network| better.iter().flatten().any(|b| b.name == network.name));
    }
    // Without the ones that are gone, the places in between are empty.
    let mut rest = networks.into_iter().flatten();
    core::array::from_fn(|_| rest.next())
}

/// Joins this network, and no other one.
pub fn join(network: Wanted) {
    if let Some(station) = &mut *STATION.lock() {
        station.join(network);
    }
}

/// Joins whichever of the saved networks is in reach.
pub fn use_saved() {
    let networks = saved::load();
    if let Some(station) = &mut *STATION.lock() {
        station.use_networks(networks);
    }
}

pub fn leave() {
    if let Some(station) = &mut *STATION.lock() {
        station.leave();
    }
}

pub fn self_test() {
    crate::util::aes::self_test();
    crate::util::sha1::self_test();
    frame::self_test();
    keys::self_test();
    saved::self_test();
    access_point::self_test();
}

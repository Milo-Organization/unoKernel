//! Networks: gets an address, finds other devices, and exchanges packets with
//! them, for the kernel itself and for programs.
//!
//! A task of its own takes packets from the card a hundred times per second.
//! Whoever waits for an answer does so as well, to notice it sooner.

mod address;
mod arp;
mod ask;
mod test;
use address::{Choice, Search};
use arp::{ARP_QUESTION, ARP_START, Neighbor, Waiting};
pub use ask::{look_up, own_address, ping, print_all};
use ask::{wait_for_config, wait_until, why_not};
pub use test::self_test;

mod buffer;
mod dhcp;
mod dns;
mod packet;
pub mod sockets;
mod tcp;
pub mod tunnel;
pub mod wifi;

use crate::abi::Error;
use crate::cpu::timer;
use crate::drivers::network::{Card, Cards, FRAME_CAPACITY, HardwareAddress};
use crate::println;
use crate::process::task;
use crate::util::random;
use crate::util::sync::{SpinGuard, SpinLock};
use core::net::Ipv4Addr;
use core::sync::atomic::{AtomicU64, Ordering};
use packet::{ARP, EVERYONE, ICMP, IPV4, Packet, Received, TCP, UDP, checksum, u16_at};
use sockets::Sockets;

/// The addresses that we use, and who else to ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Config {
    address: Ipv4Addr,
    mask: Ipv4Addr,
    router: Option<Ipv4Addr>,
    name_servers: [Option<Ipv4Addr>; 2],
}

/// Someone who waits for the answer to a ping.
#[derive(Clone, Copy)]
struct Echo {
    to: Ipv4Addr,
    number: u16,
    answered: Option<u64>,
}

/// Someone who waits for the address of a name.
struct Lookup {
    server: Ipv4Addr,
    port: u16,
    question: dns::Question,
    answer: Option<Result<dns::Answer, Error>>,
}

const MAX_NEIGHBORS: usize = 16;
const MAX_WAITERS: usize = 8;
/// How many packets this device can have on the way to itself.
const MAX_OWN: usize = 32;
/// Our pings have this number, and answers to other people's do not.
const ECHO_ID: u16 = 0x756E;

struct Network {
    cards: Cards,
    /// The card that is in use.
    card: Option<HardwareAddress>,
    config: Option<Config>,
    search: Search,
    next_step: u64,
    /// Belongs to all messages of one search.
    search_number: u32,
    choice: Option<Choice>,
    neighbors: [Option<Neighbor>; MAX_NEIGHBORS],
    waiting: Option<Waiting>,
    echoes: [Option<Echo>; MAX_WAITERS],
    lookups: [Option<Lookup>; MAX_WAITERS],
    known_names: dns::Cache,
    sockets: Sockets,
    /// Packets from this device to itself, which start at `first_own`.
    own_packets: [Packet; MAX_OWN],
    first_own: usize,
    own_count: usize,
    last_number: u16,
    /// For tests. Nothing gets sent through other cards.
    only_card: Option<HardwareAddress>,
}

static NETWORK: SpinLock<Network> = SpinLock::new(Network {
    cards: Cards::NONE,
    card: None,
    config: None,
    search: Search::Asking(0),
    next_step: 0,
    search_number: 0,
    choice: None,
    neighbors: [None; MAX_NEIGHBORS],
    waiting: None,
    echoes: [None; MAX_WAITERS],
    lookups: [const { None }; MAX_WAITERS],
    known_names: dns::Cache::EMPTY,
    sockets: Sockets::NONE,
    own_packets: [const { Packet::EMPTY }; MAX_OWN],
    first_own: 0,
    own_count: 0,
    last_number: 0,
    only_card: None,
});

/// Nobody waits while they have this lock.
fn lock() -> SpinGuard<'static, Network> {
    NETWORK.lock()
}

/// Finds the network cards and starts using them.
///
/// # Safety
/// Must be called once, with tasks and the timer running.
pub unsafe fn init(wifi_firmware: Option<&[u8]>) {
    // SAFETY: the caller promises the same.
    unsafe { wifi::init(wifi_firmware) };
    // SAFETY: the caller promises the same.
    let cards = unsafe { Cards::find(|problem| println!("network: {problem}")) };
    let count = cards.all().count();
    lock().cards = cards;
    if task::add_kernel_task("network", run).is_err() {
        println!("network: there are too many tasks");
        return;
    }
    match count {
        0 => println!("network: no card for this kernel, but USB adapters can be plugged in"),
        _ => println!("network: cards: {count}"),
    }
}

extern "sysv64" fn run() -> ! {
    loop {
        lock().update();
        if is_busy() {
            task::sleep(1);
        } else {
            task::wait_for(Some(task::next_step(10)), is_busy);
        }
    }
}

/// Until then, in milliseconds, answers to what was sent last could come in.
static BUSY_UNTIL: AtomicU64 = AtomicU64::new(0);

/// Whether it is worth it to look for packets all the time. The cards do not say when
/// they have one.
fn is_busy() -> bool {
    timer::milliseconds() < BUSY_UNTIL.load(Ordering::Relaxed)
}

/// Something was sent, or came in while an answer was missing.
fn stay_busy() {
    const PATIENCE: u64 = 100;
    let was_busy = is_busy();
    BUSY_UNTIL.store(timer::milliseconds() + PATIENCE, Ordering::Relaxed);
    if !was_busy {
        task::notify();
    }
}

fn is_on_link(config: &Config, address: Ipv4Addr) -> bool {
    config.address & config.mask == address & config.mask || address.is_link_local()
}

impl Network {
    /// Takes packets from the card, and does what is due.
    fn update(&mut self) {
        self.update_card();
        self.handle_own_packets();
        self.update_sockets();
        // What a device sends to itself arrives at once.
        self.handle_own_packets();
    }

    fn handle_own_packets(&mut self) {
        for _ in 0..self.own_count {
            let packet = core::mem::replace(&mut self.own_packets[self.first_own], Packet::EMPTY);
            self.first_own = (self.first_own + 1) % MAX_OWN;
            self.own_count -= 1;
            let _ = packet::parse_ip(&packet.as_slice()[14..])
                .and_then(|packet| self.handle_ip(EVERYONE, &packet));
        }
    }

    fn update_card(&mut self) {
        let is_in_use = |card: &Card| Some(card.address()) == self.card;
        let is_wifi = |card: &Card| matches!(card, Card::Wifi(_)) && is_in_use(card);
        wifi::update(self.cards.all().any(is_wifi));
        self.cards.update();
        let only = self.only_card;
        let is_wanted = |address| only.is_none_or(|only| only == address);
        let is_usable = |address| {
            let mut cards = self.cards.all();
            cards.any(|card| card.address() == address && card.is_connected())
        };
        // Staying with one card is better than changing back and forth.
        if !self
            .card
            .is_some_and(|card| is_usable(card) && is_wanted(card))
        {
            let card = self.cards.all().find(|card| {
                let address = card.address();
                card.is_connected() && is_wanted(address)
            });
            let card = card.map(|card| card.address());
            if self.card != card {
                self.start_over(card);
            }
        }
        if self.card.is_none() {
            return;
        }

        let mut buffer = [0; FRAME_CAPACITY];
        // More may come in all the time, and others want to run as well.
        for _ in 0..64 {
            let Some(length) = self.receive(&mut buffer) else {
                break;
            };
            // Others in the network send things all the time that nobody here waits for.
            if is_busy() {
                stay_busy();
            }
            // Damaged and unknown packets are normal, and get ignored.
            let _ = self.handle(&buffer[..length]);
        }
        let now = timer::milliseconds();
        if now >= self.next_step {
            self.go_on_with_search(now);
        }
        self.go_on_with_choice(now);
        self.ask_for_waiting(now);
    }

    fn start_over(&mut self, card: Option<HardwareAddress>) {
        self.card = card;
        self.config = None;
        self.choice = None;
        self.waiting = None;
        self.neighbors = [None; MAX_NEIGHBORS];
        self.search = Search::Asking(0);
        self.next_step = 0;
        self.search_number = self.random();
    }

    fn random(&self) -> u32 {
        random::number() as u32
    }

    fn receive(&mut self, buffer: &mut [u8; FRAME_CAPACITY]) -> Option<usize> {
        let card = self.card;
        let mut cards = self.cards.all_mut();
        let card = cards.find(|other| Some(other.address()) == card);
        card?.receive(buffer)
    }

    fn send(&mut self, packet: &Packet) -> bool {
        stay_busy();
        let card = self.card;
        let mut cards = self.cards.all_mut();
        let card = cards.find(|other| Some(other.address()) == card);
        card.is_some_and(|card| card.send(packet.as_slice()))
    }

    /// Is this an address of this device, on any network?
    fn is_own(&self, address: Ipv4Addr) -> bool {
        self.config.is_some_and(|config| config.address == address)
            || self
                .sockets
                .tunnel()
                .is_some_and(|tunnel| tunnel.address == address)
    }

    /// Names can have other addresses from now on.
    fn forget_names(&mut self) {
        self.known_names = dns::Cache::EMPTY;
    }

    /// Sends an IPv4 packet, as soon as it is clear where to.
    fn send_ip(&mut self, to: Ipv4Addr, mut packet: Packet) -> Result<(), Error> {
        if to.is_loopback() || self.is_own(to) {
            // If there is no room, it is lost, like on any other network.
            if self.own_count < MAX_OWN {
                let place = (self.first_own + self.own_count) % MAX_OWN;
                self.own_packets[place] = packet;
                self.own_count += 1;
                stay_busy();
            }
            return Ok(());
        }
        if self.tunnel_to(to).is_some() {
            self.send_through_tunnel(&packet);
            return Ok(());
        }
        let config = self.config.ok_or(Error::NoNetwork)?;
        let broadcast = config.address | !config.mask;
        if to.is_broadcast() || to == broadcast {
            packet.set_receiver(EVERYONE);
            self.send(&packet);
            return Ok(());
        }
        let next = if is_on_link(&config, to) {
            to
        } else {
            config.router.ok_or(Error::NoNetwork)?
        };
        let mut neighbors = self.neighbors.iter().flatten();
        if let Some(neighbor) = neighbors.find(|neighbor| neighbor.address == next) {
            packet.set_receiver(neighbor.hardware);
            self.send(&packet);
            return Ok(());
        }
        let now = timer::milliseconds();
        self.waiting = Some(Waiting {
            to: next,
            packet,
            until: now + 3000,
            next_question: 0,
        });
        self.ask_for_waiting(now);
        Ok(())
    }

    fn handle(&mut self, data: &[u8]) -> Option<()> {
        let to: HardwareAddress = data.get(..6)?.try_into().ok()?;
        let from: HardwareAddress = data.get(6..12)?.try_into().ok()?;
        if to != EVERYONE && Some(to) != self.card || Some(from) == self.card {
            return None;
        }
        let content = data.get(14..)?;
        match u16_at(data, 12)? {
            ARP => self.handle_arp(content),
            IPV4 => {
                let packet = packet::parse_ip(content)?;
                // These addresses never leave a device.
                if packet.from.is_loopback() || packet.to.is_loopback() {
                    return None;
                }
                // Nobody else may pretend to be in the tunnel.
                if [packet.from, packet.to]
                    .iter()
                    .any(|&a| self.tunnel_to(a).is_some())
                {
                    return None;
                }
                self.handle_ip(from, &packet)
            }
            _ => None,
        }
    }

    fn handle_ip(&mut self, sender: HardwareAddress, packet: &Received) -> Option<()> {
        let is_ours = packet.to.is_loopback() || self.is_own(packet.to);
        match packet.protocol {
            UDP => self.handle_udp(packet),
            TCP if is_ours => self.handle_tcp(packet),
            ICMP if is_ours => self.handle_icmp(sender, packet),
            _ => None,
        }
    }

    fn handle_icmp(&mut self, sender: HardwareAddress, packet: &Received) -> Option<()> {
        const ANSWER: u8 = 0;
        const QUESTION: u8 = 8;

        let content = packet.content;
        if checksum([content]) != 0 {
            return None;
        }
        match *content.first()? {
            QUESTION => {
                let from = (self.card.unwrap_or_default(), packet.to);
                let mut answer = Packet::ip(from, packet.from, ICMP, content);
                answer.set_receiver(sender);
                let content = &mut answer.bytes[14 + 20..][..content.len()];
                content[..4].copy_from_slice(&[ANSWER, 0, 0, 0]);
                let sum = checksum([content]);
                content[2..4].copy_from_slice(&sum.to_be_bytes());
                if self.tunnel_to(packet.from).is_some() {
                    self.send_through_tunnel(&answer);
                } else {
                    self.send(&answer);
                }
            }
            ANSWER if u16_at(content, 4)? == ECHO_ID => {
                let number = u16_at(content, 6)?;
                let mut echoes = self.echoes.iter_mut().flatten();
                let echo = echoes.find(|e| e.number == number && e.to == packet.from)?;
                echo.answered.get_or_insert(timer::microseconds());
                task::notify();
            }
            _ => {}
        }
        Some(())
    }

    fn handle_udp(&mut self, packet: &Received) -> Option<()> {
        let ((from, to), content) = packet::parse_udp(packet)?;
        if (to, from) == dhcp::PORTS {
            let answer = dhcp::parse(content, self.search_number, self.card?)?;
            self.handle_lease(answer);
        } else if from == dns::PORT {
            let mut lookups = self.lookups.iter_mut().flatten();
            let lookup = lookups.find(|l| l.port == to && l.server == packet.from);
            if let Some(lookup) = lookup {
                if let Some(answer) = dns::parse(content, lookup.question.as_slice()) {
                    lookup.answer.get_or_insert(answer);
                    task::notify();
                }
                return Some(());
            }
            self.deliver_message(packet, (from, to), content);
        } else {
            self.deliver_message(packet, (from, to), content);
        }
        Some(())
    }

    fn new_number(&mut self) -> u16 {
        self.last_number = self.last_number.wrapping_add(1);
        self.last_number
    }
}

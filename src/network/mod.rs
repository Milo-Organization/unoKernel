//! Networks: gets an address, finds other devices, and exchanges packets with
//! them, for the kernel itself and for programs.
//!
//! A task of its own takes packets from the card a hundred times per second.
//! Whoever waits for an answer does so as well, to notice it sooner.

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
use crate::drivers::network::{Card, Cards, FRAME_CAPACITY, HardwareAddress, ax200};
use crate::println;
use crate::process::task;
use crate::util::random;
use crate::util::sync::{SpinGuard, SpinLock};
use core::net::Ipv4Addr;
use dhcp::{Answer, Lease};
use packet::{ARP, EVERYONE, ICMP, IPV4, Packet, Received, TCP, UDP, address_at, checksum, u16_at};
use sockets::Sockets;

/// The addresses that we use, and who else to ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Config {
    address: Ipv4Addr,
    mask: Ipv4Addr,
    router: Option<Ipv4Addr>,
    name_servers: [Option<Ipv4Addr>; 2],
}

/// How far we are with getting an address from the network.
#[derive(Clone, Copy)]
enum Search {
    /// Counts how often we asked.
    Asking(u32),
    /// Someone offered this, and we want it.
    Accepting(Lease, u32),
    /// It is ours until then.
    Done(Lease, u64),
}

/// How far we are with choosing an address ourselves. That is for networks where
/// nobody gives them out, like a cable between two devices.
#[derive(Clone, Copy)]
struct Choice {
    address: Ipv4Addr,
    /// How often we asked if someone else has it.
    questions: u32,
    next_question: u64,
}

/// The hardware address of another device.
#[derive(Clone, Copy)]
struct Neighbor {
    address: Ipv4Addr,
    hardware: HardwareAddress,
    seen: u64,
}

/// A packet for a device whose hardware address we do not know yet.
struct Waiting {
    to: Ipv4Addr,
    packet: Packet,
    until: u64,
    next_question: u64,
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
        task::sleep(10);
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

    /// Asks who has an address, or answers that.
    fn send_arp(&mut self, kind: u8, to: (HardwareAddress, Ipv4Addr), own: Ipv4Addr) {
        let Some(card) = self.card else {
            return;
        };
        let receiver = if kind == ARP_QUESTION { EVERYONE } else { to.0 };
        let mut packet = Packet::new(receiver, card, ARP);
        packet.add(&ARP_START);
        packet.add(&[kind]);
        packet.add(&card);
        packet.add(&own.octets());
        packet.add(&to.0);
        packet.add(&to.1.octets());
        self.send(&packet);
    }

    fn ask_for_waiting(&mut self, now: u64) {
        let Some(waiting) = &mut self.waiting else {
            return;
        };
        if now >= waiting.until {
            self.waiting = None;
        } else if now >= waiting.next_question {
            waiting.next_question = now + 500;
            let to = waiting.to;
            if let Some(config) = self.config {
                self.send_arp(ARP_QUESTION, ([0; 6], to), config.address);
            }
        }
    }

    fn go_on_with_search(&mut self, now: u64) {
        /// After asking this often, chances are that nobody gives out addresses.
        const PATIENCE: u32 = 3;

        let (offer, tries) = match self.search {
            Search::Asking(tries) => (None, tries),
            Search::Accepting(offer, tries) => (Some(offer), tries),
            Search::Done(_, until) if now >= until => {
                self.config = None;
                (None, 0)
            }
            Search::Done(lease, _) => (Some(lease), 0),
        };
        self.search = match self.search {
            Search::Done(_, until) if now < until => self.search,
            Search::Accepting(offer, tries) if tries < PATIENCE => {
                Search::Accepting(offer, tries + 1)
            }
            Search::Accepting(..) => Search::Asking(0),
            _ => Search::Asking(tries + 1),
        };
        self.next_step = now
            + match (self.search, tries) {
                (Search::Done(..), _) => 60_000,
                (_, 0) => 1000,
                (_, 1) => 2000,
                (_, 2..5) => 4000,
                _ => 30_000,
            };
        if tries == PATIENCE && self.config.is_none() && self.choice.is_none() {
            self.choose_address();
        }

        let Some(card) = self.card else {
            return;
        };
        let message = dhcp::Message::new(self.search_number, card, offer.as_ref());
        let from = (card, Ipv4Addr::UNSPECIFIED);
        let packet = Packet::udp(from, Ipv4Addr::BROADCAST, dhcp::PORTS, message.as_slice());
        self.send(&packet);
    }

    fn choose_address(&mut self) {
        // The first and the last 256 of these are for other uses.
        let [_, _, low, high] = self.random().to_be_bytes();
        self.choice = Some(Choice {
            address: Ipv4Addr::new(169, 254, high.clamp(1, 254), low),
            questions: 0,
            next_question: 0,
        });
    }

    fn go_on_with_choice(&mut self, now: u64) {
        let Some(choice) = &mut self.choice else {
            return;
        };
        if now < choice.next_question {
            return;
        }
        let address = choice.address;
        if choice.questions == 3 {
            self.choice = None;
            self.set_config(Config {
                address,
                mask: Ipv4Addr::new(255, 255, 0, 0),
                router: None,
                name_servers: [None; 2],
            });
            return;
        }
        choice.questions += 1;
        choice.next_question = now + 500;
        self.send_arp(ARP_QUESTION, ([0; 6], address), Ipv4Addr::UNSPECIFIED);
    }

    fn set_config(&mut self, config: Config) {
        if self.config != Some(config) {
            if let Some(old) = self.config.filter(|old| old.address != config.address) {
                self.sockets.leave_address(old.address);
            }
            self.forget_names();
            self.config = Some(config);
            self.neighbors = [None; MAX_NEIGHBORS];
            self.waiting = None;
            // Tells others whose address this is now.
            self.send_arp(ARP_QUESTION, ([0; 6], config.address), config.address);
            task::notify();
        }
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

    fn handle_arp(&mut self, data: &[u8]) -> Option<()> {
        if data.get(..7)? != ARP_START {
            return None;
        }
        let kind = *data.get(7)?;
        let hardware: HardwareAddress = data.get(8..14)?.try_into().ok()?;
        let (from, to) = (address_at(data, 14)?, address_at(data, 24)?);
        if let Some(choice) = &self.choice
            && (from == choice.address || (from.is_unspecified() && to == choice.address))
        {
            self.choose_address();
            return Some(());
        }
        let own = self.config?.address;
        if from == own {
            // Two devices cannot share one. If we chose it, choose another one.
            if own.is_link_local() {
                self.config = None;
                self.choose_address();
            }
            return None;
        }
        let is_waited_for = self.waiting.as_ref().is_some_and(|w| w.to == from);
        if to == own || is_waited_for {
            self.remember(from, hardware);
        }
        if let Some(waiting) = self.waiting.take_if(|_| is_waited_for) {
            let mut packet = waiting.packet;
            packet.set_receiver(hardware);
            self.send(&packet);
        }
        if kind == ARP_QUESTION && to == own {
            self.send_arp(ARP_ANSWER, (hardware, from), own);
        }
        Some(())
    }

    /// Remembers a device. It takes the place of the one that was seen the
    /// longest time ago.
    fn remember(&mut self, address: Ipv4Addr, hardware: HardwareAddress) {
        if address.is_unspecified() || address.is_broadcast() || hardware[0] & 1 != 0 {
            return;
        }
        let places = self.neighbors.iter_mut();
        let place = places.min_by_key(|place| match place {
            Some(neighbor) if neighbor.address == address => 0,
            None => 1,
            Some(neighbor) => neighbor.seen + 2,
        });
        *place.expect("there are places") = Some(Neighbor {
            address,
            hardware,
            seen: timer::milliseconds(),
        });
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

    fn handle_lease(&mut self, answer: Answer) {
        let now = timer::milliseconds();
        match (answer, self.search) {
            (Answer::Offer(lease), Search::Asking(_)) => {
                self.search = Search::Accepting(lease, 0);
                self.next_step = 0;
            }
            (Answer::Accepted(lease), Search::Accepting(offer, _) | Search::Done(offer, _))
                if lease.address == offer.address =>
            {
                let time = u64::from(lease.time) * 1000;
                self.search = Search::Done(lease, now + time);
                self.next_step = now + time / 2;
                self.choice = None;
                self.set_config(Config {
                    address: lease.address,
                    mask: lease.mask,
                    router: lease.router,
                    name_servers: lease.name_servers,
                });
            }
            (Answer::Refused, Search::Accepting(..) | Search::Done(..)) => {
                self.config = None;
                self.search = Search::Asking(0);
                self.next_step = now + 1000;
            }
            _ => {}
        }
    }

    fn new_number(&mut self) -> u16 {
        self.last_number = self.last_number.wrapping_add(1);
        self.last_number
    }
}

/// Every question about addresses starts like this: for Ethernet and IPv4, and
/// how long their addresses are.
const ARP_START: [u8; 7] = [0, 1, 8, 0, 6, 4, 0];
const ARP_QUESTION: u8 = 1;
const ARP_ANSWER: u8 = 2;

/// Looks for packets while waiting.
fn wait_until(until: u64, mut done: impl FnMut(&mut Network) -> bool) -> bool {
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

fn why_not() -> Error {
    if task::is_stopping() {
        Error::Stopping
    } else {
        Error::TimedOut
    }
}

/// Waits until there is an address to use.
fn wait_for_config(until: u64) -> Result<Config, Error> {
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

type Asked = (Result<dns::Answer, Error>, dns::Question);

/// Asks one server once, and gives the question back.
fn ask_server(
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

pub fn self_test(wifi_firmware: Option<&[u8]>) {
    packet::self_test();
    dhcp::self_test();
    dns::self_test();
    buffer::self_test();
    tcp::self_test();
    ax200::simulated::self_test(wifi_firmware);
    wifi::self_test();

    // The virtual machine has cards of all kinds, on networks of their own.
    // Each of them has a router that answers, but does not lead anywhere.
    let mut cards = [None; 4];
    let mut count = 0;
    for (place, card) in cards.iter_mut().zip(lock().cards.all()) {
        *place = Some(card.address());
        count += 1;
    }
    assert_eq!(count, 3, "the tests need one card of each kind");
    let router = Ipv4Addr::new(10, 0, 2, 2);
    for card in cards.into_iter().flatten() {
        lock().only_card = Some(card);
        // Notices that the card is another one before anything else.
        lock().update();
        let config = wait_for_config(timer::milliseconds() + 20_000);
        let config = config.expect("the network gives out addresses");
        assert_eq!(config.address, Ipv4Addr::new(10, 0, 2, 15));
        assert_eq!(own_address(), Ok(config.address));
        // More than there are places in any list.
        for round in 0..40 {
            let result = ping(router, 2000);
            assert!(result.is_ok(), "{result:?} in round {round}");
        }
    }
    let nobody = Ipv4Addr::new(10, 0, 2, 99);
    assert_eq!(ping(nobody, 100), Err(Error::TimedOut));
    assert_eq!(ping(Ipv4Addr::LOCALHOST, 100), Ok(0));
    assert_eq!(ping(Ipv4Addr::new(10, 0, 2, 15), 100), Ok(0));
    assert_eq!(ping(Ipv4Addr::BROADCAST, 100), Err(Error::BadArgument));
    assert_eq!(look_up("10.0.2.2"), Ok(router));
    assert_eq!(look_up("not a name"), Err(Error::BadArgument));
    test_answers();
    tunnel::self_test();
    lock().only_card = None;
}

/// Pretends that packets from another device come in.
fn test_answers() {
    let mut network = lock();
    let card = network.card.expect("there is a card");
    let own = network.config.expect("there is an address").address;
    let other = ([2, 0, 0, 0, 0, 9], Ipv4Addr::new(10, 0, 2, 77));

    // Asking for our address makes us remember who asked.
    let mut question = Packet::new(EVERYONE, other.0, ARP);
    question.add(&ARP_START);
    question.add(&[ARP_QUESTION]);
    question.add(&other.0);
    question.add(&other.1.octets());
    question.add(&[0; 6]);
    question.add(&own.octets());
    assert_eq!(network.handle(question.as_slice()), Some(()));
    let knows = |network: &Network| {
        let mut neighbors = network.neighbors.iter().flatten();
        neighbors.any(|n| (n.hardware, n.address) == other)
    };
    assert!(knows(&network));
    // They get replaced one after another.
    for i in 0..MAX_NEIGHBORS as u8 {
        network.remember(Ipv4Addr::new(10, 0, 3, i), [2, 0, 0, 0, 1, i]);
    }
    assert!(network.neighbors.iter().all(Option::is_some));

    let mut content = [8, 0, 0, 0, 1, 2, 3, 4, 5];
    let sum = checksum([&content]);
    content[2..4].copy_from_slice(&sum.to_be_bytes());
    let mut ping = Packet::ip(other, own, ICMP, &content);
    ping.set_receiver(card);
    assert_eq!(network.handle(ping.as_slice()), Some(()));
    // Nobody but us may get an answer that is for someone else.
    ping.set_receiver([2; 6]);
    assert_eq!(network.handle(ping.as_slice()), None);
    for length in 0..ping.length {
        let _ = network.handle(&ping.as_slice()[..length]);
    }
    network.neighbors = [None; MAX_NEIGHBORS];
}

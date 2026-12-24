//! Wi-Fi: finds networks, joins one, and turns packets into those of Ethernet
//! and back.
//!
//! This is everything that does not depend on the card. There is no driver for a
//! real card yet, so only the tests use this, with a radio that they simulate.

mod access_point;
mod frame;
mod keys;

use crate::drivers::network::{FRAME_CAPACITY, HardwareAddress};
use crate::util::sha1;
use crate::util::text::Text;
use frame::{Frame, Received};
use keys::{Handshake, KEY_MESSAGE, Keys, Random};

/// What a driver has to offer. None of this may wait.
trait Radio {
    fn address(&self) -> HardwareAddress;
    /// The channels that it may use here.
    fn channels(&self) -> &[u8];
    fn set_channel(&mut self, channel: u8);
    /// Sends a packet, without the checksum. The card repeats it until the
    /// receiver confirms it.
    fn send(&mut self, packet: &[u8]) -> bool;
    /// Returns the length of the next packet.
    fn receive(&mut self, buffer: &mut [u8; frame::CAPACITY]) -> Option<usize>;
}

/// The name of a network. Most are text, but they can be anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Name {
    bytes: [u8; 32],
    length: usize,
}

impl Name {
    fn new(name: &[u8]) -> Option<Self> {
        let mut bytes = [0; 32];
        bytes.get_mut(..name.len())?.copy_from_slice(name);
        Some(Self {
            bytes,
            length: name.len(),
        })
    }

    fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    /// For showing it to someone.
    fn to_text(self) -> Text {
        let parts = self.as_slice().utf8_chunks();
        Text::new(parts.flat_map(|part| part.valid().chars()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Security {
    /// Everyone can join, and read what others send.
    None,
    /// With a password, in a way that we know.
    Password,
    Unknown,
}

/// A network that is in reach.
#[derive(Clone, Copy)]
struct Network {
    name: Name,
    /// The hardware address of its access point.
    address: HardwareAddress,
    channel: u8,
    security: Security,
    /// What it says about that. We have to check it again later.
    security_element: ([u8; 64], usize),
    seen: u64,
}

/// Why there is no connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Problem {
    NotFound,
    /// The access point does not let us in.
    Refused,
    NoAnswer,
    WrongPassword,
    /// The network does not have the security that we want.
    Unsupported,
}

/// The network that someone wants to use.
struct Wanted {
    name: Name,
    /// What the password gets turned into, if there is one.
    key: Option<[u8; 32]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Listens on one channel after another. This is the number of the next one.
    Searching(usize),
    Proving,
    Joining,
    Handshake,
    Connected,
}

const MAX_NETWORKS: usize = 32;
/// Access points say something about ten times per second.
const TIME_ON_CHANNEL: u64 = 120;
const PATIENCE: u64 = 300;
const HANDSHAKE_PATIENCE: u64 = 4000;
const TRIES: u32 = 4;
/// Without a word for this long, the access point is not in reach any more.
const LONGEST_SILENCE: u64 = 5000;
/// How long to remember networks from the last search.
const MEMORY: u64 = 30_000;

/// A device that uses a network. Times are in milliseconds.
struct Station<R> {
    radio: R,
    networks: [Option<Network>; MAX_NETWORKS],
    wanted: Option<Wanted>,
    step: Step,
    /// The one that we join, or are in.
    current: Option<Network>,
    problem: Option<Problem>,
    keys: Keys,
    handshake: Option<Handshake>,
    next_step: u64,
    tries: u32,
    last_number: u16,
    /// The number of the last packet that came in, to notice repeated ones.
    last_received: Option<u16>,
    /// Makes random numbers that nobody can guess.
    random_key: Random,
    random_count: u64,
}

impl<R: Radio> Station<R> {
    fn new(radio: R, random_key: Random) -> Self {
        Self {
            radio,
            networks: [None; MAX_NETWORKS],
            wanted: None,
            step: Step::Searching(0),
            current: None,
            problem: None,
            keys: Keys::default(),
            handshake: None,
            next_step: 0,
            tries: 0,
            last_number: 0,
            last_received: None,
            random_key,
            random_count: 0,
        }
    }

    /// Joins a network, now and whenever it is in reach. The password is empty
    /// if there is none. Returns false if the network cannot have these.
    fn join(&mut self, name: &[u8], password: &str) -> bool {
        let (Some(name), 0 | 8..=63) = (Name::new(name), password.len()) else {
            return false;
        };
        self.leave();
        let key = (!password.is_empty())
            .then(|| sha1::key_from_password(password.as_bytes(), name.as_slice()));
        self.wanted = Some(Wanted { name, key });
        true
    }

    fn leave(&mut self) {
        const LEAVING: [u8; 2] = [3, 0];
        if let Some(network) = self.current
            && self.step != Step::Proving
        {
            let mut frame = self.frame_for(&network, frame::REJECT);
            frame.add(&LEAVING);
            self.radio.send(frame.as_slice());
        }
        self.wanted = None;
        self.search(None);
    }

    fn is_connected(&self) -> bool {
        self.step == Step::Connected
    }

    fn search(&mut self, problem: Option<Problem>) {
        self.step = Step::Searching(0);
        self.next_step = 0;
        self.current = None;
        self.problem = problem;
        self.handshake = None;
        self.keys = Keys::default();
    }

    /// Does what is due.
    fn update(&mut self, now: u64) {
        if now < self.next_step {
            return;
        }
        match self.step {
            Step::Searching(place) => {
                if let Some(&channel) = self.radio.channels().get(place) {
                    self.radio.set_channel(channel);
                    self.step = Step::Searching(place + 1);
                    self.next_step = now + TIME_ON_CHANNEL;
                } else {
                    self.finish_search(now);
                }
            }
            Step::Proving | Step::Joining if self.tries < TRIES => {
                self.tries += 1;
                self.next_step = now + PATIENCE;
                self.ask();
            }
            Step::Proving | Step::Joining => self.search(Some(Problem::NoAnswer)),
            Step::Handshake => {
                // Both ends proved nothing yet, so this is all that we know.
                let has_answered = self.handshake.as_ref().is_some_and(|h| h.has_answered);
                self.search(Some(match has_answered {
                    true => Problem::WrongPassword,
                    false => Problem::NoAnswer,
                }));
            }
            Step::Connected => self.search(Some(Problem::NotFound)),
        }
    }

    fn finish_search(&mut self, now: u64) {
        self.step = Step::Searching(0);
        for place in &mut self.networks {
            place.take_if(|network| now > network.seen + MEMORY);
        }
        let Some(wanted) = &self.wanted else {
            return;
        };
        let security = match wanted.key {
            Some(_) => Security::Password,
            None => Security::None,
        };
        let mut networks = self.networks.iter().flatten();
        let Some(network) = networks.find(|network| network.name == wanted.name) else {
            self.problem.get_or_insert(Problem::NotFound);
            return;
        };
        // Anyone can use a name, so never do with less security than asked for.
        if network.security != security {
            self.problem = Some(Problem::Unsupported);
            return;
        }
        let network = *network;
        self.radio.set_channel(network.channel);
        self.current = Some(network);
        self.go_to(Step::Proving, now);
    }

    fn go_to(&mut self, step: Step, now: u64) {
        self.step = step;
        self.tries = 0;
        self.next_step = match step {
            Step::Handshake => now + HANDSHAKE_PATIENCE,
            Step::Connected => now + LONGEST_SILENCE,
            _ => now,
        };
        if step == Step::Connected {
            self.problem = None;
        }
    }

    /// Starts a packet for the access point.
    fn frame_for(&mut self, network: &Network, kind: u8) -> Frame {
        self.last_number = self.last_number.wrapping_add(1);
        let addresses = [network.address, self.radio.address(), network.address];
        Frame::new(kind, 0, addresses, self.last_number)
    }

    fn ask(&mut self) {
        /// In steps of 500 kilobits per second. The marked ones are a must.
        const RATES: [u8; 8] = [0x82, 0x84, 0x8B, 0x96, 12, 18, 24, 36];
        const MORE_RATES: [u8; 4] = [48, 72, 96, 108];
        const IS_NETWORK: u16 = 1 << 0;
        const HAS_SECURITY: u16 = 1 << 4;
        const SHORT_START: u16 = 1 << 5;

        let Some(network) = self.current else {
            return;
        };
        let frame = if self.step == Step::Proving {
            // This does not prove anything yet, but has to be there.
            let mut frame = self.frame_for(&network, frame::PROVE);
            frame.add(&[0, 0, 1, 0, 0, 0]);
            frame
        } else {
            let has_password = network.security == Security::Password;
            let security = if has_password { HAS_SECURITY } else { 0 };
            let mut frame = self.frame_for(&network, frame::JOIN);
            frame.add(&(IS_NETWORK | SHORT_START | security).to_le_bytes());
            frame.add(&[10, 0]); // how often we listen
            frame.add_element(frame::NAME, network.name.as_slice());
            frame.add_element(frame::RATES, &RATES);
            frame.add_element(frame::MORE_RATES, &MORE_RATES);
            if has_password {
                frame.add_element(frame::SECURITY, &keys::SECURITY);
            }
            frame
        };
        self.radio.send(frame.as_slice());
    }

    /// Sends an Ethernet packet.
    fn send(&mut self, packet: &[u8]) -> bool {
        let Some((to, content)) = packet.split_first_chunk::<6>() else {
            return false;
        };
        // Our address comes next, and then the kind of the content.
        self.is_connected()
            && content.len() >= 8
            && self.send_data(to, &content[6..], self.keys.are_ready())
    }

    fn send_data(&mut self, to: &HardwareAddress, content: &[u8], encrypt: bool) -> bool {
        let Some(network) = self.current else {
            return false;
        };
        self.last_number = self.last_number.wrapping_add(1);
        let addresses = [network.address, self.radio.address(), *to];
        let new = |flags| {
            Frame::new(
                frame::DATA,
                frame::TO_NETWORK | flags,
                addresses,
                self.last_number,
            )
        };
        let parts = [&frame::CONTENT_START, content];
        let frame = if encrypt {
            self.keys.seal(new(frame::IS_ENCRYPTED), &parts)
        } else {
            let mut frame = new(0);
            parts.iter().for_each(|part| frame.add(part));
            Some(frame)
        };
        frame.is_some_and(|frame| self.radio.send(frame.as_slice()))
    }

    /// Returns the length of the next Ethernet packet. Handles everything that
    /// comes in before that.
    fn receive(&mut self, buffer: &mut [u8; FRAME_CAPACITY], now: u64) -> Option<usize> {
        let mut packet = [0; frame::CAPACITY];
        loop {
            let length = self.radio.receive(&mut packet)?;
            let Some(frame) = frame::parse(&packet[..length]) else {
                continue;
            };
            let own = self.radio.address();
            if frame.to != own && frame.to[0] & 1 == 0 || frame.from == own {
                continue;
            }
            if frame.is_data() {
                if let Some(length) = self.handle_data(&frame, buffer, now) {
                    return Some(length);
                }
            } else if frame.kind == frame::BEACON {
                let _ = self.handle_beacon(&frame, now);
            } else {
                let _ = self.handle_management(&frame, now);
            }
        }
    }

    fn handle_beacon(&mut self, frame: &Received, now: u64) -> Option<()> {
        const HAS_SECURITY: u8 = 1 << 4;

        // The time, how often it comes, and what the network can do.
        let flags = *frame.content.get(10)?;
        let elements = frame.content.get(12..)?;
        let name = Name::new(frame::element(elements, frame::NAME)?)?;
        let channel = *frame::element(elements, frame::CHANNEL)?.first()?;
        if name.as_slice().iter().all(|&byte| byte == 0) {
            return None; // it hides its name
        }
        let security_data = frame::element(elements, frame::SECURITY);
        let mut security_element = ([0; 64], 0);
        let security = match security_data {
            None if flags & HAS_SECURITY == 0 => Security::None,
            Some(data) if keys::is_supported(data) => {
                let (bytes, length) = &mut security_element;
                bytes.get_mut(..data.len())?.copy_from_slice(data);
                *length = data.len();
                Security::Password
            }
            _ => Security::Unknown,
        };
        let network = Network {
            name,
            address: frame.from,
            channel,
            security,
            security_element,
            seen: now,
        };
        if let Some(current) = &self.current
            && current.address == network.address
            && self.step == Step::Connected
        {
            self.next_step = now + LONGEST_SILENCE;
        }
        let places = self.networks.iter_mut();
        let place = places.min_by_key(|place| match place {
            Some(known) if (known.address, known.name) == (network.address, name) => 0,
            None => 1,
            Some(known) => known.seen + 2,
        });
        *place? = Some(network);
        Some(())
    }

    fn handle_management(&mut self, frame: &Received, now: u64) -> Option<()> {
        let network = self.current?;
        if frame.from != network.address {
            return None;
        }
        let number = |place: usize| {
            let bytes = frame.content.get(place..place + 2)?;
            Some(u16::from_le_bytes(bytes.try_into().ok()?))
        };
        match (frame.kind, self.step) {
            (frame::PROVE, Step::Proving) if number(2)? == 2 => {
                if number(4)? == 0 {
                    self.go_to(Step::Joining, now);
                    self.update(now);
                } else {
                    self.search(Some(Problem::Refused));
                }
            }
            (frame::JOIN_ANSWER, Step::Joining) => {
                self.last_received = None;
                let password_key = self.wanted.as_ref().and_then(|wanted| wanted.key);
                match password_key {
                    _ if number(2)? != 0 => self.search(Some(Problem::Refused)),
                    None => self.go_to(Step::Connected, now),
                    Some(key) => {
                        let addresses = [self.radio.address(), network.address];
                        let random = self.random();
                        let security = network.security_element;
                        self.handshake = Some(Handshake::new(key, addresses, security, random));
                        self.go_to(Step::Handshake, now);
                    }
                }
            }
            (frame::REJECT | frame::LEAVE, step) if !matches!(step, Step::Searching(_)) => {
                let handshake = self.handshake.as_ref();
                let is_wrong = step == Step::Handshake && handshake.is_some_and(|h| h.has_answered);
                self.search(Some(match is_wrong {
                    true => Problem::WrongPassword,
                    false => Problem::Refused,
                }));
            }
            _ => {}
        }
        Some(())
    }

    fn random(&mut self) -> Random {
        self.random_count += 1;
        let signer = sha1::Signer::new(&self.random_key);
        let mut random = [0; 32];
        for (number, part) in (0u8..).zip(random.chunks_mut(sha1::SIZE)) {
            let signed = signer.sign(&[&self.random_count.to_le_bytes(), &[number]]);
            part.copy_from_slice(&signed[..part.len()]);
        }
        random
    }

    /// Turns a packet into one of Ethernet, unless it is about keys.
    fn handle_data(
        &mut self,
        frame: &Received,
        buffer: &mut [u8; FRAME_CAPACITY],
        now: u64,
    ) -> Option<usize> {
        const TYPICAL_KINDS: usize = 8;

        let network = self.current?;
        let is_in_use = matches!(self.step, Step::Handshake | Step::Connected);
        let direction = frame.flags & (frame::TO_NETWORK | frame::FROM_NETWORK);
        // The third address says who sent it at first, which could be us.
        if !is_in_use
            || direction != frame::FROM_NETWORK
            || frame.from != network.address
            || frame.third == self.radio.address()
        {
            return None;
        }
        if frame.is_repeated() && self.last_received == Some(frame.number) {
            return None;
        }
        self.last_received = Some(frame.number);

        let mut content = [0; frame::CAPACITY];
        let length = if frame.is_encrypted() {
            self.keys.open(frame, &mut content)?
        } else {
            content[..frame.content.len()].copy_from_slice(frame.content);
            frame.content.len()
        };
        let content = &content[..length];
        if length < TYPICAL_KINDS || !content.starts_with(&frame::CONTENT_START) {
            return None;
        }
        let kind = u16::from_be_bytes([content[6], content[7]]);
        if kind == KEY_MESSAGE {
            self.handle_keys(&content[8..], frame.is_encrypted(), now);
            return None;
        }
        // Only messages about keys may come without encryption.
        if !self.is_connected() || self.handshake.is_some() && !frame.is_encrypted() {
            return None;
        }
        let packet = buffer.get_mut(..12 + length - 6)?;
        packet[..6].copy_from_slice(&frame.to);
        packet[6..12].copy_from_slice(&frame.third);
        packet[12..].copy_from_slice(&content[6..]);
        Some(packet.len())
    }

    fn handle_keys(&mut self, message: &[u8], is_encrypted: bool, now: u64) {
        let (Some(network), Some(handshake)) = (self.current, &mut self.handshake) else {
            return;
        };
        let was_ready = self.keys.are_ready();
        if let Some(answer) = handshake.handle(message, &mut self.keys) {
            let mut content = [0; 2 + keys::LONGEST_MESSAGE];
            let answer = answer.as_slice();
            content[..2].copy_from_slice(&KEY_MESSAGE.to_be_bytes());
            content[2..][..answer.len()].copy_from_slice(answer);
            // The access point only starts to use the keys after our last answer,
            // which can get lost. So answer the same way as it asked.
            let content = &content[..2 + answer.len()];
            self.send_data(&network.address, content, is_encrypted);
        }
        if !was_ready && self.keys.are_ready() {
            self.go_to(Step::Connected, now);
        }
    }
}

pub fn self_test() {
    crate::util::aes::self_test();
    sha1::self_test();
    frame::self_test();
    keys::self_test();
    access_point::self_test();
}

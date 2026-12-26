//! Another device in the network, and how to reach it. Packets go through a relay until
//! both have found a direct way.

use crate::server::map::Node;
use crate::tunnel::disco::{Message, Number, is_usable};
use crate::tunnel::noise::{Key, Pair};
use crate::tunnel::ways::Ways;
use crate::tunnel::wireguard::{Stamp, Tunnel};
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use uno::network::Place;
use uno::tls::boxes::BoxKey;

// All times are in milliseconds.
/// Without packets for this long, there is no need for a direct way.
const UNUSED: u64 = 30_000;
/// How often to check a direct way, and how long it counts without an answer.
const CHECK: u64 = 3_000;
const TRUSTED: u64 = 8_000;
/// How often to look for one, first and later.
const LOOK: u64 = 5_000;
const LOOK_LATER: u64 = 30_000;
/// A ping without an answer until then does not count.
const PATIENCE: u64 = 5_000;
const MAX_WAITING: usize = 64;
const MAX_PLACES: usize = 24;

struct Way {
    place: Place,
    until: u64,
    /// How long an answer takes.
    time: u64,
}

/// What sending something takes, besides the other device itself.
pub struct Tools<'a> {
    pub ways: &'a mut Ways,
    /// The keys of our tunnels, and those for finding a direct way.
    pub own: &'a Pair,
    pub disco: &'a Pair,
    /// Where others could reach us.
    pub places: &'a [Place],
    pub now: u64,
    pub stamp: Stamp,
}

pub struct Peer {
    pub node: Node,
    pub tunnel: Tunnel,
    /// Made when it is needed, because that takes a moment.
    box_key: Option<BoxKey>,
    way: Option<Way>,
    pings: Vec<(Number, Place, u64)>,
    /// Places that the other device has told us itself, or where it came from.
    places: Vec<Place>,
    waiting: VecDeque<Vec<u8>>,
    used: Option<u64>,
    looks: u32,
    next_look: u64,
}

impl Peer {
    pub fn new(node: Node) -> Self {
        Self {
            node,
            tunnel: Tunnel::default(),
            box_key: None,
            way: None,
            pings: Vec::new(),
            places: Vec::new(),
            waiting: VecDeque::new(),
            used: None,
            looks: 0,
            next_look: 0,
        }
    }

    /// Takes over what is new about the device. If it has other keys, everything that
    /// belongs to the old ones ends.
    pub fn change(&mut self, node: Node) {
        if self.node.key != node.key {
            *self = Self::new(node);
            return;
        }
        if self.node.disco != node.disco {
            (self.box_key, self.way) = (None, None);
            self.places.clear();
        }
        self.node = node;
    }

    pub fn is_used(&self, now: u64) -> bool {
        self.used.is_some_and(|used| now - used < UNUSED)
    }

    pub fn is_direct(&self, now: u64) -> bool {
        self.way.as_ref().is_some_and(|way| now < way.until)
    }

    /// Sends something that is encrypted already.
    pub fn send(&self, message: &[u8], tools: &mut Tools) {
        match &self.way {
            Some(way) if tools.now < way.until => tools.ways.send(way.place, message),
            _ => self.send_relayed(message, tools),
        }
    }

    fn send_relayed(&self, message: &[u8], tools: &mut Tools) {
        let (region, now) = (self.node.region, tools.now);
        if region != 0 {
            tools
                .ways
                .send_relayed(region, &self.node.key, message, now);
        }
    }

    /// Sends a packet of this device through the tunnel. If there is none yet, the
    /// packet waits for that.
    pub fn send_packet(&mut self, packet: &[u8], tools: &mut Tools) {
        self.used = Some(tools.now);
        match self.tunnel.seal(packet, tools.now) {
            Some(message) => self.send(&message, tools),
            None => {
                if self.waiting.len() == MAX_WAITING {
                    self.waiting.pop_front();
                }
                self.waiting.push_back(packet.to_vec());
                self.ask(tools);
            }
        }
    }

    fn ask(&mut self, tools: &mut Tools) {
        let (now, stamp) = (tools.now, tools.stamp);
        let message = self.tunnel.ask(tools.own, &self.node.key, now, stamp);
        if let Some(message) = message {
            self.send(&message, tools);
        }
    }

    /// Sends what has waited, after there is a tunnel. Something has to go through it,
    /// because the other end waits for that.
    pub fn send_waiting(&mut self, tools: &mut Tools) {
        if self.waiting.is_empty() {
            self.waiting.push_back(Vec::new());
        }
        for packet in core::mem::take(&mut self.waiting) {
            if let Some(message) = self.tunnel.seal(&packet, tools.now) {
                self.send(&message, tools);
            }
        }
    }

    /// Something came in through the tunnel.
    pub fn notice(&mut self, now: u64) {
        self.used = Some(now);
    }

    /// Does what is due.
    pub fn update(&mut self, tools: &mut Tools) {
        let now = tools.now;
        self.tunnel.forget_old(now);
        if self.tunnel.must_ask(now) {
            self.ask(tools);
        }
        if !self.tunnel.is_asking() && !self.tunnel.is_open(now) {
            // Nobody has answered for so long that these are of no use any more.
            self.waiting.clear();
        }
        if self.tunnel.must_answer(now)
            && let Some(message) = self.tunnel.seal(&[], now)
        {
            self.send(&message, tools);
        }
        self.pings.retain(|(.., at)| now - at < PATIENCE);
        if self.is_used(now) && now >= self.next_look {
            self.look(tools);
        }
    }

    /// Checks the direct way, or looks for one.
    fn look(&mut self, tools: &mut Tools) {
        let now = tools.now;
        if let Some(way) = self.way.as_ref().filter(|way| now < way.until) {
            self.next_look = now + CHECK;
            self.ping(way.place, tools);
            return;
        }
        (self.way, self.looks) = (None, self.looks + 1);
        self.next_look = now + if self.looks > 3 { LOOK_LATER } else { LOOK };
        self.ping_all(tools);
        // The other end has to do the same, or its router lets nothing in.
        let message = Message::Call(tools.places.to_vec());
        if let Some(message) = self.seal(&message, tools) {
            self.send_relayed(&message, tools);
        }
    }

    fn ping_all(&mut self, tools: &mut Tools) {
        let mut places = self.node.places.clone();
        places.extend_from_slice(&self.places);
        places.sort_unstable();
        places.dedup();
        for place in places {
            self.ping(place, tools);
        }
    }

    fn ping(&mut self, place: Place, tools: &mut Tools) {
        let mut number = [0; 12];
        uno::fill_with_random(&mut number);
        let message = Message::Ping(number, tools.own.public);
        if let Some(message) = self.seal(&message, tools) {
            self.pings.push((number, place, tools.now));
            tools.ways.send(place, &message);
        }
    }

    fn seal(&mut self, message: &Message, tools: &Tools) -> Option<Vec<u8>> {
        let key = self.box_key(tools.disco)?;
        Some(message.seal(tools.disco, key))
    }

    fn box_key(&mut self, own: &Pair) -> Option<&BoxKey> {
        let other = self.node.disco?;
        Some({ &mut self.box_key }.get_or_insert_with(|| BoxKey::new(&own.secret, &other)))
    }

    fn add_place(&mut self, place: Place) {
        if is_usable(place) && !self.places.contains(&place) && !self.node.places.contains(&place) {
            if self.places.len() == MAX_PLACES {
                self.places.remove(0);
            }
            self.places.push(place);
        }
    }

    /// Handles a message about finding a way. Without a `place`, it came through the
    /// relay with this number.
    pub fn handle(&mut self, packet: &[u8], place: Option<Place>, relay: u16, tools: &mut Tools) {
        let key = self.box_key(tools.disco);
        let Some(message) = key.and_then(|key| Message::open(key, packet)) else {
            return;
        };
        match (message, place) {
            // The key is there so that nobody passes off someone else's device as theirs.
            (Message::Ping(_, key), _) if key != self.node.key => {}
            (Message::Ping(number, _), Some(place)) => {
                if let Some(answer) = self.seal(&Message::Pong(number, place), tools) {
                    tools.ways.send(place, &answer);
                }
                self.add_place(place);
                let is_asked = self.pings.iter().any(|(_, other, _)| *other == place);
                if !self.is_direct(tools.now) && !is_asked {
                    self.ping(place, tools);
                }
            }
            (Message::Ping(number, _), None) => {
                // Relays have no place, but this one stands for them.
                let place = (uno::network::Ipv4Addr::new(127, 3, 3, 40), relay);
                if let Some(answer) = self.seal(&Message::Pong(number, place), tools) {
                    let to = &self.node.key;
                    tools.ways.send_relayed(relay, to, &answer, tools.now);
                }
            }
            (Message::Pong(number, _), Some(_)) => self.handle_answer(number, tools.now),
            (Message::Call(places), None) => {
                places.into_iter().for_each(|place| self.add_place(place));
                self.ping_all(tools);
            }
            _ => {}
        }
    }

    fn handle_answer(&mut self, number: Number, now: u64) {
        let ping = self.pings.iter().position(|(other, ..)| *other == number);
        let Some((_, place, at)) = ping.map(|ping| self.pings.swap_remove(ping)) else {
            return;
        };
        let time = now - at;
        let is_better = self.way.as_ref().is_none_or(|way| {
            way.place == place || now >= way.until || time + time / 4 + 2 < way.time
        });
        if is_better {
            self.looks = 0;
            self.way = Some(Way {
                place,
                until: now + TRUSTED,
                time,
            });
        }
    }
}

/// Is this the device with that key for finding ways?
pub fn has_disco(peer: &Peer, key: &Key) -> bool {
    peer.node.disco.as_ref() == Some(key)
}

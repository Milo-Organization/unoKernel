//! The ways to other devices: our own port for direct ones, and connections to relay
//! servers.

use crate::server::stream::Problem;
use crate::tunnel::disco::{Number, stun};
use crate::tunnel::noise::{Key, Pair};
use crate::tunnel::relay::{Region, Relay};
use alloc::string::String;
use alloc::vec::Vec;
use uno::Error;
use uno::network::{Place, Port};
use uno::screen::Wait;
use uno::threads::{self, Thread};

/// The port that Tailscale likes to use.
const USUAL_PORT: u16 = 41641;

// All times are in milliseconds.
/// Relays that are not our home close after not being used for this long.
const UNUSED: u64 = 60_000;
/// They say something every minute.
const QUIET: u64 = 130_000;
/// How often to ask the relay for our place, so that routers do not forget us.
const LOOK_AGAIN: u64 = 25_000;
/// How long to wait for the relays to answer before choosing one.
const CHOICE_TIME: u64 = 1500;
/// How many packets can wait for a relay to connect.
const MAX_WAITING: usize = 32;

enum State {
    Connecting(Thread<Result<Relay, Problem>>),
    Open(Relay),
    Failed { until: u64 },
}

struct Link {
    region: Region,
    state: State,
    waiting: Vec<(Key, Vec<u8>)>,
    used: u64,
    tries: u32,
}

/// Asking relays for our place, which also tells which one is the closest.
#[derive(Default)]
struct Look {
    asked: Vec<(Number, u16, u64)>,
    /// How long an answer took, in milliseconds.
    answers: Vec<(u16, u64)>,
    since: u64,
    next: u64,
}

pub struct Ways {
    port: Port,
    own: Pair,
    links: Vec<Link>,
    regions: Vec<Region>,
    look: Look,
    /// The relay where others can always reach us, or zero before there is one.
    pub home: u16,
    /// Where our packets seem to come from for others.
    pub place: Option<Place>,
}

impl Ways {
    pub fn new(own: &Pair) -> Result<Self, Error> {
        Ok(Self {
            port: Port::new(USUAL_PORT).or_else(|_| Port::new(0))?,
            own: own.clone(),
            links: Vec::new(),
            regions: Vec::new(),
            look: Look::default(),
            home: 0,
            place: None,
        })
    }

    pub fn port(&self) -> u16 {
        self.port.number()
    }

    pub fn set_regions(&mut self, regions: &[Region]) {
        if self.regions == regions {
            return;
        }
        self.regions = regions.to_vec();
        self.links
            .retain(|link| self.regions.contains(&link.region));
        self.look = Look::default();
        if !self.regions.iter().any(|region| region.number == self.home) {
            self.home = 0;
        }
    }

    pub fn home_name(&self) -> &str {
        let mut regions = self.regions.iter();
        let home = regions.find(|region| region.number == self.home);
        home.map_or("", |region| &region.name)
    }

    /// Is the connection to our own relay there?
    pub fn is_home_open(&self) -> bool {
        let mut links = self.links.iter();
        links.any(|link| link.region.number == self.home && matches!(link.state, State::Open(_)))
    }

    /// Is something going on that nothing wakes us up for?
    pub fn is_connecting(&self) -> bool {
        let is_choosing = self.home == 0 && !self.regions.is_empty();
        let mut links = self.links.iter();
        is_choosing || links.any(|link| matches!(link.state, State::Connecting(_)))
    }

    /// Everything that can wake us up.
    pub fn add_inputs<'a>(&'a self, waits: &mut Vec<Wait<'a>>) {
        waits.push(self.port.input());
        for link in &self.links {
            if let State::Open(relay) = &link.state {
                waits.push(relay.input());
            }
        }
    }

    /// Sends directly. Nobody can tell whether it arrives.
    pub fn send(&self, to: Place, packet: &[u8]) {
        let _ = self.port.send(to, packet);
    }

    /// Sends through a relay, and connects to it if there is no connection yet.
    pub fn send_relayed(&mut self, number: u16, to: &Key, packet: &[u8], now: u64) {
        let Some(link) = self.link(number, now) else {
            return;
        };
        link.used = now;
        if let State::Open(relay) = &mut link.state {
            match relay.send(to, packet) {
                Ok(()) => return,
                Err(_) => link.fail(now),
            }
        }
        if link.waiting.len() < MAX_WAITING {
            link.waiting.push((*to, packet.to_vec()));
        }
    }

    fn link(&mut self, number: u16, now: u64) -> Option<&mut Link> {
        let is_it = |link: &Link| link.region.number == number;
        if let Some(place) = self.links.iter().position(is_it) {
            return self.links.get_mut(place);
        }
        let mut regions = self.regions.iter();
        let region = regions.find(|region| region.number == number)?.clone();
        self.links.push(Link {
            region,
            state: State::Failed { until: 0 },
            waiting: Vec::new(),
            used: now,
            tries: 0,
        });
        self.links.last_mut()
    }

    /// Returns a direct packet that is there, and where it came from.
    pub fn receive(&self, buffer: &mut [u8]) -> Option<(usize, Place)> {
        self.port.receive(buffer, 0).ok()
    }

    /// Returns what the relays have brought, with the relay and who it is from.
    pub fn receive_relayed(&mut self, now: u64) -> Vec<(u16, Key, Vec<u8>)> {
        let mut all = Vec::new();
        for link in &mut self.links {
            let State::Open(relay) = &mut link.state else {
                continue;
            };
            let Ok(packets) = relay.receive() else {
                link.fail(now);
                continue;
            };
            if !packets.is_empty() {
                link.used = now;
            }
            let number = link.region.number;
            all.extend(packets.into_iter().map(|(from, data)| (number, from, data)));
        }
        all
    }

    /// Goes on with whatever is there to do.
    pub fn update(&mut self, now: u64) {
        self.go_on_looking(now);
        let home = self.home;
        if home != 0
            && let Some(link) = self.link(home, now)
        {
            link.used = now;
        }
        self.links.retain(|link| now - link.used < UNUSED);
        for link in &mut self.links {
            link.update(&self.own, home, now);
        }
    }

    fn go_on_looking(&mut self, now: u64) {
        if self.regions.is_empty() {
            return;
        }
        if now >= self.look.next {
            self.look.next = now + LOOK_AGAIN;
            self.look.since = now;
            self.look.asked.clear();
            self.look.answers.clear();
            let home = self.home;
            for region in &self.regions {
                let is_wanted = home == 0 || region.number == home;
                if let Some(address) = region.address
                    && is_wanted
                    && region.stun_port != 0
                {
                    let mut number = [0; 12];
                    uno::fill_with_random(&mut number);
                    let question = stun::question(&number);
                    let _ = self.port.send((address, region.stun_port), &question);
                    self.look.asked.push((number, region.number, now));
                }
            }
        }
        let is_over = now - self.look.since >= CHOICE_TIME;
        if self.home == 0 && (is_over || self.look.asked.is_empty()) {
            let regions = &self.regions;
            let is_fine = |number: u16| {
                let mut regions = regions.iter();
                regions.any(|region| region.number == number && !region.is_avoided)
            };
            let answers = self.look.answers.iter();
            let best = answers.filter(|(number, _)| is_fine(*number));
            let best = best.min_by_key(|(_, time)| *time);
            // Some networks do not let these questions through.
            let first = regions.iter().find(|region| !region.is_avoided);
            let first = first.or(regions.first()).map_or(0, |region| region.number);
            self.home = best.map_or(first, |(number, _)| *number);
        }
    }

    /// Reads a packet from a relay that tells our place. Returns whether it was one.
    pub fn handle_place(&mut self, data: &[u8], now: u64) -> bool {
        let Some((number, place)) = stun::read_answer(data) else {
            return false;
        };
        let mut asked = self.look.asked.iter();
        if let Some(&(_, region, at)) = asked.find(|(other, ..)| *other == number) {
            self.look.answers.push((region, now - at));
            self.place = Some(place);
        }
        true
    }
}

impl Link {
    fn fail(&mut self, now: u64) {
        let delay = 1000 << self.tries.min(5);
        self.tries += 1;
        self.state = State::Failed { until: now + delay };
    }

    fn update(&mut self, own: &Pair, home: u16, now: u64) {
        match &mut self.state {
            State::Failed { until } if now >= *until => {
                let (region, own) = (self.region.clone(), own.clone());
                match threads::start(move || Relay::new(&region, &own)) {
                    Ok(thread) => self.state = State::Connecting(thread),
                    Err(_) => self.fail(now),
                }
            }
            State::Connecting(thread) if thread.is_done() => {
                let state = State::Failed { until: 0 };
                let State::Connecting(thread) = core::mem::replace(&mut self.state, state) else {
                    return;
                };
                let relay = thread.wait().and_then(|mut relay| {
                    relay.set_home(self.region.number == home)?;
                    for (to, packet) in self.waiting.drain(..) {
                        relay.send(&to, &packet)?;
                    }
                    Ok(relay)
                });
                match relay {
                    Ok(relay) => {
                        self.tries = 0;
                        self.state = State::Open(relay);
                    }
                    Err(_) => self.fail(now),
                }
            }
            State::Open(relay) if now.saturating_sub(relay.heard) > QUIET => self.fail(now),
            _ => {}
        }
    }
}

/// How a device is reached right now, for the person to read.
pub fn describe(is_direct: bool, relay: &str) -> String {
    if is_direct {
        "direct".into()
    } else {
        alloc::format!("relay {relay}")
    }
}

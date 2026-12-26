//! The part that runs in the background with root: it brings packets from this device
//! to the others and back.

use crate::local::door::Door;
use crate::local::names;
use crate::local::saved::Saved;
use crate::server::control::{About, Control};
use crate::server::map::{Map, short};
use crate::server::stream::{Problem, Server};
use crate::tunnel::disco::{is_usable, sender_of};
use crate::tunnel::filter::Packet;
use crate::tunnel::noise::{Key, Pair};
use crate::tunnel::peer::{Peer, Tools, has_disco};
use crate::tunnel::ways::{Ways, describe};
use crate::tunnel::wireguard::{self, Stamp, stamp};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt::Write;
use uno::abi::MAX_MESSAGE;
use uno::network::{self, Ipv4Addr, Place, Tunnel};
use uno::screen::Wait;
use uno::{Error, abi};

/// All addresses in Tailscale networks start with these many bits of 100.64.0.0.
const NETWORK_LENGTH: u32 = 10;
/// How often to look at everything if nothing happens, in milliseconds.
const STEP: u64 = 500;
const SHORT_STEP: u64 = 50;
/// How many packets to handle before looking at something else.
const AT_ONCE: usize = 128;

/// Everything that only exists while it is turned on.
struct Connected {
    ways: Ways,
    /// For finding direct ways. These keys are new each time.
    disco: Pair,
    peers: Vec<Peer>,
    tunnel: Option<OwnTunnel>,
}

struct OwnTunnel {
    address: Ipv4Addr,
    ending: String,
    tunnel: Tunnel,
}

pub struct Service {
    saved: Saved,
    control: Control,
    map: Map,
    connected: Option<Connected>,
    /// What does not work on this device itself.
    problem: Option<Problem>,
    last_stamp: Stamp,
    about: About,
}

/// Runs until the device gets turned off.
pub fn run() -> Result<(), Error> {
    let mut door = Door::new()?;
    let mut service = Service {
        saved: Saved::load(),
        control: Control::new(),
        map: Map::default(),
        connected: None,
        problem: None,
        last_stamp: [0; 12],
        about: About::default(),
    };
    // The proof of having root has to be there before someone needs it.
    service.save();
    loop {
        let mut waits = Vec::new();
        door.add_inputs(&mut waits);
        service.add_inputs(&mut waits);
        // The kernel takes this many, and the rest gets looked at a bit later.
        waits.truncate(256);
        let _ = Wait::any(&waits, service.step());
        service.update();
        door.update(|command| service.do_command(command));
    }
}

impl Service {
    fn save(&mut self) {
        if let Err(error) = self.saved.store() {
            // Without a disk, all of this only lasts until the device gets turned off.
            if !matches!(error, Error::NoStorage | Error::NotFormatted) {
                self.problem = Some(format!("the keys cannot be saved: {error}"));
            }
        }
    }

    /// How long nothing has to happen until we look at everything again.
    fn step(&self) -> u64 {
        let Some(connected) = &self.connected else {
            return if self.saved.is_on { STEP } else { abi::FOREVER };
        };
        if self.control.is_connecting() || connected.ways.is_connecting() {
            SHORT_STEP
        } else {
            STEP
        }
    }

    fn add_inputs<'a>(&'a self, waits: &mut Vec<Wait<'a>>) {
        waits.extend(self.control.input());
        if let Some(connected) = &self.connected {
            waits.extend(connected.tunnel.as_ref().map(|own| own.tunnel.input()));
            connected.ways.add_inputs(waits);
        }
    }

    fn update(&mut self) {
        if !self.saved.is_on {
            return;
        }
        let now = uno::uptime();
        if self.connected.is_none() {
            match Ways::new(&self.saved.node) {
                Ok(ways) => {
                    self.connected = Some(Connected {
                        ways,
                        disco: Pair::new(),
                        peers: Vec::new(),
                        tunnel: None,
                    });
                    self.control.start();
                }
                Err(error) => {
                    self.problem = Some(format!("no port is free: {error}"));
                    return;
                }
            }
        }
        self.update_control(now);
        self.update_about();
        self.bring_packets(now);
    }

    /// Hears what is new in the network, and adjusts everything to that.
    fn update_control(&mut self, now: u64) {
        let Some(connected) = &mut self.connected else {
            return;
        };
        let disco = connected.disco.public;
        let news = self
            .control
            .update(&mut self.saved, &disco, &self.about, now);
        if news.has_new_key {
            // Everyone knows this device by its key, so it starts again as another one.
            self.save();
            self.connected = None;
            self.map = Map::default();
            self.control.stop();
            return;
        }
        if news.messages.is_empty() {
            return;
        }
        let may_be_plain = self.saved.server.starts_with("http://");
        for message in &news.messages {
            self.map.update(message, may_be_plain);
        }
        connected.ways.set_regions(&self.map.regions);
        let mut old = core::mem::take(&mut connected.peers);
        connected.peers = { self.map.others.iter() }
            .filter(|node| !node.is_expired)
            .map(|node| {
                let place = old.iter().position(|peer| peer.node.id == node.id);
                match place {
                    Some(place) => {
                        let mut peer = old.swap_remove(place);
                        peer.change(node.clone());
                        peer
                    }
                    None => Peer::new(node.clone()),
                }
            })
            .collect();
        self.update_tunnel();
    }

    /// Opens the tunnel, or another one if the address has changed.
    fn update_tunnel(&mut self) {
        let Some(connected) = &mut self.connected else {
            return;
        };
        let Some(address) = self.map.own.as_ref().and_then(|own| own.address) else {
            return;
        };
        let ending = self.map.ending();
        let is_right = |own: &OwnTunnel| own.address == address && own.ending == ending;
        if connected.tunnel.as_ref().is_some_and(is_right) {
            return;
        }
        connected.tunnel = None;
        match Tunnel::new(address, NETWORK_LENGTH, names::SERVER, ending) {
            Ok(tunnel) => {
                self.problem = None;
                connected.tunnel = Some(OwnTunnel {
                    address,
                    ending: ending.into(),
                    tunnel,
                });
            }
            Err(error) => self.problem = Some(format!("the tunnel does not open: {error}")),
        }
    }

    /// Finds out where others could reach this device.
    fn update_about(&mut self) {
        let Some(connected) = &self.connected else {
            return;
        };
        let port = connected.ways.port();
        let mut places = Vec::new();
        if let Ok(address) = network::own_address() {
            places.push((address, port));
        }
        places.retain(|&place| is_usable(place));
        let local = places.len();
        let outside = connected.ways.place.filter(|&place| is_usable(place));
        places.extend(outside.filter(|place| !places.contains(place)));
        let about = About {
            home: connected.ways.home,
            places,
            local,
        };
        if about != self.about {
            self.about = about;
        }
    }

    /// A time for asking for new keys, which always has to be later than the last one.
    fn new_stamp(&mut self) -> Stamp {
        let now = match self.map.clock {
            Some(clock) => clock + uno::uptime(),
            None => uno::time().unwrap_or(0) * 1000,
        };
        self.last_stamp = stamp(now).max(self.last_stamp);
        self.last_stamp
    }

    fn bring_packets(&mut self, now: u64) {
        let stamp = self.new_stamp();
        let Some(connected) = &mut self.connected else {
            return;
        };
        connected.ways.update(now);
        let mut buffer = [0; MAX_MESSAGE];
        for (relay, from, data) in connected.ways.receive_relayed(now) {
            let arrival = Arrival::Relayed(relay, from);
            self.handle_outer(&data, arrival, now, stamp);
        }
        for _ in 0..AT_ONCE {
            let Some(connected) = &self.connected else {
                return;
            };
            let Some((length, place)) = connected.ways.receive(&mut buffer) else {
                break;
            };
            self.handle_outer(&buffer[..length], Arrival::Direct(place), now, stamp);
        }
        for _ in 0..AT_ONCE {
            let own = self.connected.as_ref().and_then(|c| c.tunnel.as_ref());
            let Some(Ok(length)) = own.map(|own| own.tunnel.take(&mut buffer, 0)) else {
                break;
            };
            self.handle_inner(&buffer[..length], now, stamp);
        }
        if let Some((peers, mut tools)) = self.split(now, stamp) {
            peers.iter_mut().for_each(|peer| peer.update(&mut tools));
        }
    }

    /// The other devices, and what they need for sending something.
    fn split(&mut self, now: u64, stamp: Stamp) -> Option<(&mut Vec<Peer>, Tools<'_>)> {
        let connected = self.connected.as_mut()?;
        let tools = Tools {
            ways: &mut connected.ways,
            own: &self.saved.node,
            disco: &connected.disco,
            places: &self.about.places,
            now,
            stamp,
        };
        Some((&mut connected.peers, tools))
    }

    /// Handles a packet of this device for another one.
    fn handle_inner(&mut self, data: &[u8], now: u64, stamp: Stamp) -> Option<()> {
        let packet = Packet::parse(data)?;
        let data = &data[..packet.length];
        if packet.to == names::SERVER {
            let answer = names::answer(data, |name| self.map.find_name(name))?;
            let own = self.connected.as_ref()?.tunnel.as_ref()?;
            return own.tunnel.bring(&answer).ok();
        }
        self.map.filter.remember(&packet);
        let (peers, mut tools) = self.split(now, stamp)?;
        let mut peers = peers.iter_mut();
        let peer = peers.find(|peer| peer.node.address == Some(packet.to))?;
        peer.send_packet(data, &mut tools);
        Some(())
    }

    /// Handles something from outside, which can be from anyone.
    fn handle_outer(
        &mut self,
        data: &[u8],
        arrival: Arrival,
        now: u64,
        stamp: Stamp,
    ) -> Option<()> {
        if let Some(sender) = sender_of(data) {
            let (peers, mut tools) = self.split(now, stamp)?;
            let peer = peers.iter_mut().find(|peer| has_disco(peer, &sender))?;
            let (place, relay) = match arrival {
                Arrival::Direct(place) => (Some(place), 0),
                // The relay says who it is from, and that has to be the same one.
                Arrival::Relayed(relay, from) if from == peer.node.key => (None, relay),
                Arrival::Relayed(..) => return None,
            };
            peer.handle(data, place, relay, &mut tools);
            return Some(());
        }
        if matches!(arrival, Arrival::Direct(_))
            && self.connected.as_mut()?.ways.handle_place(data, now)
        {
            return Some(());
        }
        let &[kind, 0, 0, 0] = data.first_chunk()? else {
            return None;
        };
        if kind == wireguard::START {
            let start = wireguard::read_start(&self.saved.node, data)?;
            let (peers, mut tools) = self.split(now, stamp)?;
            let mut peers = peers.iter_mut();
            let peer = peers.find(|peer| peer.node.key == start.other)?;
            let answer = peer.tunnel.answer(start, now)?;
            peer.send(&answer, &mut tools);
            return Some(());
        }
        let number = wireguard::number_of(data)?;
        let (peers, mut tools) = self.split(now, stamp)?;
        let mut peers = peers.iter_mut();
        let peer = peers.find(|peer| peer.tunnel.has_number(number))?;
        match kind {
            wireguard::ANSWER => {
                if peer.tunnel.finish(tools.own, data, now) {
                    peer.send_waiting(&mut tools);
                }
            }
            wireguard::DATA => {
                let data = peer.tunnel.open(data, now)?;
                let address = peer.node.address?;
                let packet = Packet::parse(&data)?;
                peer.notice(now);
                let own = self.connected.as_ref()?.tunnel.as_ref()?;
                // Nobody can speak for another device, or reach further than this one.
                let is_fine = packet.from == address && packet.to == own.address;
                if is_fine && self.map.filter.lets_in(&packet) {
                    let _ = own.tunnel.bring(&data[..packet.length]);
                }
            }
            _ => {}
        }
        Some(())
    }

    /// Does what another program on this device asks for, and returns the answer.
    fn do_command(&mut self, command: &str) -> String {
        let (word, rest) = command.split_once(' ').unwrap_or((command, ""));
        match word {
            "status" => return self.status(),
            "up" | "down" => self.turn(word == "up"),
            "sign-out" | "server" => {
                let (proof, server) = rest.split_once(' ').unwrap_or((rest, ""));
                if proof != self.saved.proof {
                    return "this takes root\n".into();
                }
                if word == "server" && Server::parse(server).is_none() {
                    return "this is no link to a server\n".into();
                }
                self.control.sign_out(&self.saved);
                self.turn(false);
                // The next one who signs in gets another device.
                self.saved.node = Pair::new();
                self.saved.machine = Pair::new();
                if word == "server" {
                    self.saved.server = server.into();
                }
                self.save();
            }
            _ => return "there is no such command\n".into(),
        }
        "ok\n".into()
    }

    fn turn(&mut self, is_on: bool) {
        if self.saved.is_on != is_on {
            self.saved.is_on = is_on;
            self.save();
        }
        if !is_on {
            self.control.stop();
            self.connected = None;
            self.map = Map::default();
            self.about = About::default();
            self.problem = None;
        }
    }

    /// Everything that people may want to know, one thing in each line.
    fn status(&self) -> String {
        let now = uno::uptime();
        let mut text = String::new();
        let own = self.connected.as_ref().and_then(|c| c.tunnel.as_ref());
        let state = match own {
            _ if !self.saved.is_on => "off",
            _ if self.control.link.is_some() => "sign-in",
            Some(_) if self.control.is_open() => "on",
            _ => "connecting",
        };
        let _ = writeln!(text, "state {state}");
        let problem = self.problem.as_ref().or(self.control.problem.as_ref());
        for (name, value) in [("problem", problem), ("link", self.control.link.as_ref())] {
            if let Some(value) = value {
                // A line break would look like something else.
                let _ = writeln!(text, "{name} {}", value.replace(['\r', '\n'], " "));
            }
        }
        let (Some(connected), Some(own)) = (&self.connected, own) else {
            return text;
        };
        let name = self.map.own.as_ref().map_or("", |own| short(&own.name));
        let relay = if connected.ways.is_home_open() {
            connected.ways.home_name()
        } else {
            ""
        };
        let _ = writeln!(text, "address {}\nname {name}", own.address);
        let _ = writeln!(text, "network {}\nuser {}", self.map.network, self.map.user);
        let _ = writeln!(text, "relay {relay}");
        for peer in &connected.peers {
            let node = &peer.node;
            let Some(address) = node.address else {
                continue;
            };
            let is_online = if node.is_online { "online" } else { "offline" };
            let way = if peer.is_used(now) && peer.tunnel.is_open(now) {
                let mut regions = self.map.regions.iter();
                let region = regions.find(|region| region.number == node.region);
                describe(
                    peer.is_direct(now),
                    region.map_or("", |region| &region.name),
                )
            } else {
                "-".to_string()
            };
            let system = if node.system.is_empty() {
                "-"
            } else {
                &node.system
            };
            let name = short(&node.name);
            let system = system.replace(' ', "-");
            let _ = writeln!(text, "device {address} {is_online} {name} {system} {way}");
        }
        text
    }
}

/// How something came in.
#[derive(Clone, Copy)]
enum Arrival {
    Direct(Place),
    /// Through a relay, which says who has sent it.
    Relayed(u16, Key),
}

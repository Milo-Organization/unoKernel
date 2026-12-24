//! A network card that is not there: a program gets the packets for certain
//! addresses, and brings back the answers. That is how a private network works that
//! goes through others, like Tailscale.

use super::packet::{self, Packet};
use super::sockets::{Kind, take_message};
use super::{Network, lock};
use crate::abi::{Error, MAX_MESSAGE, TUNNEL_PACKET};
use crate::process::task;
use crate::util::text::Text;
use core::net::Ipv4Addr;

/// The most data in a TCP packet that fits through.
pub const LARGEST_SEGMENT: u16 = TUNNEL_PACKET as u16 - 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tunnel {
    /// The address of this device in there.
    pub address: Ipv4Addr,
    /// Has a one for each bit that all addresses in there have in common.
    pub mask: Ipv4Addr,
    /// Who to ask for the addresses of names that end with a dot and `names`, or
    /// that have no dot.
    pub name_server: Ipv4Addr,
    pub names: Text,
}

impl Tunnel {
    pub fn has(&self, address: Ipv4Addr) -> bool {
        address & self.mask == self.address & self.mask
    }

    /// Is this name one that only the name server in there may know?
    pub fn knows(&self, name: &str) -> bool {
        let name = name.trim_end_matches('.');
        let own = self.names.as_str();
        !name.contains('.')
            || !own.is_empty()
                && name.len() > own.len()
                && name.is_char_boundary(name.len() - own.len())
                && name[name.len() - own.len()..].eq_ignore_ascii_case(own)
                && name[..name.len() - own.len()].ends_with('.')
    }
}

impl Network {
    /// The tunnel that leads to an address.
    pub(super) fn tunnel_to(&self, address: Ipv4Addr) -> Option<Tunnel> {
        self.sockets.tunnel().filter(|tunnel| tunnel.has(address))
    }

    /// Gives a packet to the program that has the tunnel. If it does not keep up,
    /// the packet is lost.
    pub(super) fn send_through_tunnel(&mut self, packet: &Packet) {
        self.sockets.fill_tunnel(&packet.as_slice()[14..]);
        task::notify();
    }

    /// Handles a packet that came through the tunnel.
    fn handle_from_tunnel(&mut self, tunnel: &Tunnel, data: &[u8]) -> Option<()> {
        let packet = packet::parse_ip(data)?;
        let is_right =
            packet.to == tunnel.address && packet.from != tunnel.address && tunnel.has(packet.from);
        is_right.then(|| self.handle_ip(packet::EVERYONE, &packet))?
    }
}

/// Opens a tunnel, and returns its number. There can only be one.
pub fn open(tunnel: Tunnel) -> Result<u64, Error> {
    let is_private = |address: Ipv4Addr| {
        !(address.is_loopback()
            || address.is_unspecified()
            || address.is_multicast()
            || address.is_broadcast())
    };
    if !is_private(tunnel.address) || tunnel.mask.to_bits().leading_ones() < 8 {
        return Err(Error::BadArgument);
    }
    let mut network = lock();
    if network.sockets.tunnel().is_some() {
        return Err(Error::AlreadyInUse);
    }
    let id = network.sockets.add_tunnel(task::current_id(), tunnel)?;
    network.forget_names();
    Ok(id)
}

/// Brings a packet to this device, as if a network card had received it.
pub fn bring(id: u64, data: &[u8]) -> Result<(), Error> {
    let mut network = lock();
    let Kind::Tunnel(tunnel, _) = network.sockets.find(id, task::current_id())? else {
        return Err(Error::BadArgument);
    };
    let tunnel = *tunnel;
    // Whatever makes no sense is lost, like everywhere.
    let _ = network.handle_from_tunnel(&tunnel, data);
    Ok(())
}

pub fn self_test() {
    let address = Ipv4Addr::new(100, 64, 1, 2);
    let tunnel = Tunnel {
        address,
        mask: Ipv4Addr::new(255, 192, 0, 0),
        name_server: Ipv4Addr::new(100, 100, 100, 100),
        names: Text::new("home.example".chars()),
    };
    assert!(tunnel.has(Ipv4Addr::new(100, 127, 255, 1)));
    assert!(!tunnel.has(Ipv4Addr::new(100, 128, 0, 1)));
    for (name, is_known) in [
        ("laptop", true),
        ("laptop.", true),
        ("laptop.HOME.example", true),
        ("home.example", false),
        ("myhome.example", false),
        ("example.com", false),
    ] {
        assert_eq!(tunnel.knows(name), is_known, "{name}");
    }

    let id = open(tunnel).expect("there is none yet");
    assert_eq!(open(tunnel), Err(Error::AlreadyInUse));
    let other = Ipv4Addr::new(100, 64, 1, 3);
    let from_other = ([0; 6], other);
    // What asks this device gets an answer through the tunnel.
    let mut question = [8, 0, 0, 0, 1, 2, 3, 4];
    let sum = packet::checksum([&question]);
    question[2..4].copy_from_slice(&sum.to_be_bytes());
    let ping = |to| Packet::ip(from_other, to, packet::ICMP, &question);
    assert_eq!(bring(id, &ping(address).as_slice()[14..]), Ok(()));
    let mut buffer = [0; MAX_MESSAGE];
    let mut take = || {
        let mut network = lock();
        let Ok(Kind::Tunnel(_, waiting)) = network.sockets.find(id, task::current_id()) else {
            panic!("it is open");
        };
        let (length, ..) = take_message(waiting, &mut buffer)?;
        let packet = packet::parse_ip(&buffer[..length]).expect("it is fine");
        Some((packet.from, packet.to, packet.protocol))
    };
    assert_eq!(take(), Some((address, other, packet::ICMP)));
    // Nothing gets further than this device.
    assert_eq!(bring(id, &ping(other).as_slice()[14..]), Ok(()));
    assert_eq!(take(), None);
    assert_eq!(super::ping(other, 30), Err(Error::TimedOut));
    assert_eq!(take(), Some((address, other, packet::ICMP)));
    assert_eq!(super::ping(address, 30), Ok(0));
    assert_eq!(super::sockets::close(id), Ok(()));
    assert_eq!(lock().sockets.tunnel(), None);
}

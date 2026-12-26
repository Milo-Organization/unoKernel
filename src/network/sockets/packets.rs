//! What packets do with sockets.

use super::{Kind, MAX_MESSAGE, MAX_PENDING, MAX_SOCKETS, NOBODY, Sockets};
use crate::abi::Error;
use crate::cpu::timer;
use crate::network::Network;
use crate::network::buffer::Buffer;
use crate::network::packet::Received;
use crate::network::tcp::{self, Connection, Segment};
use crate::network::tunnel::LARGEST_SEGMENT;
use crate::process::task;
use core::net::Ipv4Addr;

/// Puts a message into a buffer with its length, and who it is from. Without enough
/// room, it is lost.
pub(super) fn add_message(buffer: &mut Buffer, from: Ipv4Addr, port: u16, data: &[u8]) -> bool {
    if data.len() > MAX_MESSAGE || buffer.free() < data.len() + 8 {
        return false;
    }
    buffer.add(&(data.len() as u16).to_le_bytes());
    buffer.add(&from.to_bits().to_le_bytes());
    buffer.add(&port.to_le_bytes());
    buffer.add(data);
    true
}

/// Takes the next one out again.
pub fn take_message(buffer: &mut Buffer, data: &mut [u8]) -> Option<(usize, Ipv4Addr, u16)> {
    let mut header = [0; 8];
    if buffer.take(&mut header) == 0 {
        return None;
    }
    let [a, b, c, d, e, f, g, h] = header;
    let length = usize::from(u16::from_le_bytes([a, b]));
    let count = length.min(data.len());
    buffer.read_at(0, &mut data[..count]);
    buffer.remove(length);
    let address = Ipv4Addr::from_bits(u32::from_le_bytes([c, d, e, f]));
    Some((count, address, u16::from_le_bytes([g, h])))
}

impl Network {
    /// A port that nothing uses, for something that does not care which.
    pub(super) fn free_port(&self, is_used: impl Fn(&Sockets, u16) -> bool) -> u16 {
        const FIRST: u16 = 0xC000;
        let start = self.random() as u16;
        let ports = (0..=u16::MAX - FIRST).map(|i| FIRST | start.wrapping_add(i));
        { ports }
            .find(|&port| !is_used(&self.sockets, port))
            .unwrap_or(FIRST)
    }

    pub(crate) fn handle_tcp(&mut self, packet: &Received) -> Option<()> {
        let segment = tcp::parse(packet)?;
        let (from, to) = segment.ports;
        let now = timer::milliseconds();
        for socket in self.sockets.list.iter_mut().flatten() {
            if let Kind::Connection(connection, _) = &mut socket.kind
                && connection.own == (packet.to, to)
                && connection.other == (packet.from, from)
            {
                connection.handle(&segment, now);
                task::notify();
                return Some(());
            }
        }
        if segment.is_start() && self.accept(packet, &segment).is_some() {
            return Some(());
        }
        let refusal = segment.refusal()?;
        self.send_segment(packet.to, packet.from, refusal);
        Some(())
    }

    /// Agrees to a connection, if a program waits for some on this port.
    pub(super) fn accept(&mut self, packet: &Received, segment: &Segment) -> Option<()> {
        let (from, to) = segment.ports;
        let (listener, owner) = self
            .sockets
            .list
            .iter()
            .flatten()
            .find(|socket| matches!(socket.kind, Kind::Listener(port) if port == to))
            .map(|socket| (socket.id, socket.owner))?;
        let is_pending =
            |kind: &&Kind| matches!(kind, Kind::Connection(_, Some(id)) if *id == listener);
        if self.sockets.kinds().filter(is_pending).count() < MAX_PENDING {
            let (own, other) = ((packet.to, to), (packet.from, from));
            let mut connection = Connection::agree(own, other, self.random(), segment).ok()?;
            if self.tunnel_to(packet.from).is_some() {
                connection.limit_packets(LARGEST_SEGMENT);
            }
            let kind = Kind::Connection(connection, Some(listener));
            self.sockets.add(owner, kind).ok()?;
        }
        // Without room, the other end will ask again.
        Some(())
    }

    /// Lets all connections send what is due, and forgets those that are over.
    pub(crate) fn update_sockets(&mut self) {
        let now = timer::milliseconds();
        for place in 0..MAX_SOCKETS {
            // Sending needs the rest of the network, so take it out for that.
            let Some(mut socket) = self.sockets.list[place].take() else {
                continue;
            };
            if let Kind::Connection(connection, _) = &mut socket.kind {
                let had_problem = connection.problem().is_some();
                let (from, to) = (connection.own.0, connection.other.0);
                connection.go_on(now, |segment| self.send_segment(from, to, segment));
                if !had_problem && connection.problem().is_some() {
                    task::notify();
                }
                if socket.owner == NOBODY {
                    // What was sent still has to arrive, even if more comes in.
                    connection.discard_received();
                    if connection.is_over(now) {
                        continue;
                    }
                    if connection.is_done() {
                        // It only stays to answer if something comes twice.
                        connection.release_memory();
                    }
                }
            }
            self.sockets.list[place] = Some(socket);
        }
    }

    pub(crate) fn deliver_message(&mut self, packet: &Received, ports: (u16, u16), data: &[u8]) {
        let sockets = self.sockets.list.iter_mut().flatten();
        for socket in sockets {
            if let Kind::Port(port, buffer) = &mut socket.kind
                && *port == ports.1
                && add_message(buffer, packet.from, ports.0, data)
            {
                task::notify();
                return;
            }
        }
    }

    pub(super) fn close(&mut self, place: usize) {
        let now = timer::milliseconds();
        let Some(socket) = &mut self.sockets.list[place] else {
            return;
        };
        let id = socket.id;
        if let Kind::Channel(channel) = &mut socket.kind {
            // The other end can still read what was sent.
            if let Some(other) = channel.other.take()
                && let Some(other) = self.sockets.channel(other)
            {
                other.other = None;
            }
            self.sockets.list[place] = None;
            task::notify();
            return;
        }
        if let Kind::Connection(connection, listener) = &mut socket.kind
            && listener.is_none()
            && !connection.is_over(now)
        {
            // What was sent already still has to arrive.
            connection.close(now);
            socket.owner = NOBODY;
            return;
        }
        let socket = self.sockets.list[place].take();
        match socket.map(|socket| socket.kind) {
            Some(Kind::Connection(connection, _)) => {
                if let Some(reset) = connection.reset() {
                    self.send_segment(connection.own.0, connection.other.0, reset);
                }
            }
            Some(Kind::Listener(_) | Kind::Door(_)) => {
                // Nobody can accept these any more.
                for place in 0..MAX_SOCKETS {
                    if let Some(socket) = &self.sockets.list[place]
                        && match &socket.kind {
                            Kind::Connection(_, from) => *from == Some(id),
                            Kind::Channel(channel) => channel.door == Some(id),
                            _ => false,
                        }
                    {
                        self.close(place);
                    }
                }
            }
            Some(Kind::Tunnel(tunnel, _)) => {
                self.sockets.leave_address(tunnel.address);
                self.forget_names();
                task::notify();
            }
            _ => {}
        }
    }

    /// Where to find us, for someone at the other address.
    pub(crate) fn own_address_for(&self, other: Ipv4Addr) -> Result<Ipv4Addr, Error> {
        if other.is_loopback() {
            return Ok(other);
        }
        if let Some(tunnel) = self.tunnel_to(other) {
            return Ok(tunnel.address);
        }
        self.config
            .map(|config| config.address)
            .ok_or(Error::NoNetwork)
    }
}

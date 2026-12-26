//! All sockets, and finding the one that something is for.

use super::{NOBODY, add_message};
use crate::abi::Error;
use crate::network::buffer::Buffer;
use crate::network::tcp::Connection;
use crate::network::tunnel::Tunnel;
use crate::util::text::Text;
use core::net::Ipv4Addr;

/// How many there can be at once, for all programs together.
pub(super) const MAX_SOCKETS: usize = 256;

pub(super) struct Socket {
    pub(super) id: u64,
    /// The task that opened it.
    pub(super) owner: u64,
    pub(super) kind: Kind,
}

#[allow(
    clippy::large_enum_variant,
    reason = "they never move except to be looked at"
)]
pub enum Kind {
    /// With the listener that it came in through, until a program accepts it.
    Connection(Connection, Option<u64>),
    Listener(u16),
    /// Every message in the buffer has its length, address and port before it.
    Port(u16, Buffer),
    /// One end of a channel.
    Channel(Channel),
    /// Waits for programs that want a channel to whoever has this name.
    Door(Text),
    /// Has packets for the program that brings them to the other end. They are in the
    /// buffer like the messages of a port.
    Tunnel(Tunnel, Buffer),
}

pub struct Channel {
    /// What the other end has sent.
    pub(super) received: Buffer,
    /// The number of the other end, until that is closed.
    pub(super) other: Option<u64>,
    /// The door that it came in through, until a program accepts it.
    pub(super) door: Option<u64>,
}

pub struct Sockets {
    pub(super) list: [Option<Socket>; MAX_SOCKETS],
    pub(super) last_id: u64,
}

impl Sockets {
    pub const NONE: Self = Self {
        list: [const { None }; MAX_SOCKETS],
        last_id: 0,
    };

    pub(super) fn add(&mut self, owner: u64, kind: Kind) -> Result<u64, Error> {
        // Connections that are done only stay for a while to be sure.
        // The oldest one has to leave if there is no other place.
        let places = self.list.iter_mut().filter_map(|place| match place {
            None => Some((0, place)),
            Some(Socket {
                id,
                owner: NOBODY,
                kind: Kind::Connection(connection, _),
            }) if connection.is_done() => Some((*id, place)),
            _ => None,
        });
        let (_, place) = places
            .min_by_key(|(id, _)| *id)
            .ok_or(Error::TooManyTasks)?;
        self.last_id += 1;
        *place = Some(Socket {
            id: self.last_id,
            owner,
            kind,
        });
        Ok(self.last_id)
    }

    /// Finds one that belongs to a task.
    pub fn find(&mut self, id: u64, owner: u64) -> Result<&mut Kind, Error> {
        self.list
            .iter_mut()
            .flatten()
            .find(|socket| socket.id == id && socket.owner == owner)
            .map(|socket| &mut socket.kind)
            .ok_or(Error::BadArgument)
    }

    /// Finds an end of a channel, whoever it belongs to.
    pub(super) fn channel(&mut self, id: u64) -> Option<&mut Channel> {
        let mut all = self.list.iter_mut().flatten();
        match &mut all.find(|socket| socket.id == id)?.kind {
            Kind::Channel(channel) => Some(channel),
            _ => None,
        }
    }

    /// Makes both ends of a channel. The second one is for `other`, which can
    /// also have to accept it first.
    pub(super) fn add_channel(
        &mut self,
        owner: u64,
        other: u64,
        door: Option<u64>,
    ) -> Result<(u64, u64), Error> {
        let new = |door| {
            Ok(Kind::Channel(Channel {
                received: Buffer::new()?,
                other: None,
                door,
            }))
        };
        let first = self.add(owner, new(None)?)?;
        let second = new(door).and_then(|kind| self.add(other, kind));
        let second = second.inspect_err(|_| self.remove(first))?;
        for (one, other) in [(first, second), (second, first)] {
            if let Some(channel) = self.channel(one) {
                channel.other = Some(other);
            }
        }
        Ok((first, second))
    }

    pub(super) fn remove(&mut self, id: u64) {
        for place in &mut self.list {
            place.take_if(|socket| socket.id == id);
        }
    }

    /// Sends as much through a channel as there is room for.
    pub(super) fn send_through(&mut self, id: u64, data: &[u8]) -> Result<usize, Error> {
        let channel = self.channel(id).ok_or(Error::BadArgument)?;
        let other = channel.other.ok_or(Error::Disconnected)?;
        let other = self.channel(other).ok_or(Error::Disconnected)?;
        Ok(other.received.add(data))
    }

    pub(super) fn connection(&mut self, id: u64, owner: u64) -> Result<&mut Connection, Error> {
        match self.find(id, owner)? {
            Kind::Connection(connection, None) => Ok(connection),
            _ => Err(Error::BadArgument),
        }
    }

    pub(super) fn kinds(&self) -> impl Iterator<Item = &Kind> {
        self.list.iter().flatten().map(|socket| &socket.kind)
    }

    /// The door with a name, and who has it.
    pub(super) fn door(&self, name: Text) -> Option<(u64, u64)> {
        let mut all = self.list.iter().flatten();
        all.find(|socket| matches!(socket.kind, Kind::Door(other) if other == name))
            .map(|socket| (socket.id, socket.owner))
    }

    pub fn tunnel(&self) -> Option<Tunnel> {
        self.kinds().find_map(|kind| match kind {
            Kind::Tunnel(tunnel, _) => Some(*tunnel),
            _ => None,
        })
    }

    pub fn add_tunnel(&mut self, owner: u64, tunnel: Tunnel) -> Result<u64, Error> {
        self.add(owner, Kind::Tunnel(tunnel, Buffer::new()?))
    }

    /// Adds a packet for the program that has the tunnel, if there is room.
    pub fn fill_tunnel(&mut self, packet: &[u8]) {
        for socket in self.list.iter_mut().flatten() {
            if let Kind::Tunnel(_, buffer) = &mut socket.kind {
                add_message(buffer, Ipv4Addr::UNSPECIFIED, 0, packet);
            }
        }
    }

    pub(super) fn is_listening(&self, port: u16) -> bool {
        self.kinds()
            .any(|kind| matches!(kind, Kind::Listener(other) if *other == port))
    }

    pub(super) fn has_port(&self, port: u16) -> bool {
        self.kinds()
            .any(|kind| matches!(kind, Kind::Port(other, _) if *other == port))
    }

    pub(super) fn uses_port(&self, port: u16) -> bool {
        self.kinds()
            .any(|kind| matches!(kind, Kind::Connection(connection, _) if connection.own.1 == port))
    }

    /// The addresses of this device changed, so nothing works any more that used
    /// the old one.
    pub fn leave_address(&mut self, address: Ipv4Addr) {
        for socket in self.list.iter_mut().flatten() {
            if let Kind::Connection(connection, _) = &mut socket.kind
                && connection.own.0 == address
            {
                connection.fail(Error::Disconnected);
            }
        }
    }
}

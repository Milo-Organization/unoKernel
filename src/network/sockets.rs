//! What programs use to talk to other devices: connections, places that wait for
//! connections, and ports for single messages.
//!
//! Channels are connections between programs on this device. They work without
//! any network, and instead of a port, whoever waits for them has a name.

use super::buffer::Buffer;
use super::packet::{Packet, Received};
use super::tcp::{self, Connection, Segment};
use super::tunnel::{self, LARGEST_SEGMENT, Tunnel};
use super::{Network, lock, wait_for_config, wait_until, why_not};
use crate::abi::{self, Error};
use crate::cpu::timer;
use crate::process::task;
use crate::util::text::Text;
use core::net::Ipv4Addr;

/// How many there can be at once, for all programs together.
const MAX_SOCKETS: usize = 256;
/// How many connections can wait for a program to accept them.
const MAX_PENDING: usize = 8;
/// The most that fits into a single message.
pub const MAX_MESSAGE: usize = abi::MAX_MESSAGE;

/// Nobody uses it any more, but it is not over yet.
const NOBODY: u64 = 0;

struct Socket {
    id: u64,
    /// The task that opened it.
    owner: u64,
    kind: Kind,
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
    received: Buffer,
    /// The number of the other end, until that is closed.
    other: Option<u64>,
    /// The door that it came in through, until a program accepts it.
    door: Option<u64>,
}

pub struct Sockets {
    list: [Option<Socket>; MAX_SOCKETS],
    last_id: u64,
}

impl Sockets {
    pub const NONE: Self = Self {
        list: [const { None }; MAX_SOCKETS],
        last_id: 0,
    };

    fn add(&mut self, owner: u64, kind: Kind) -> Result<u64, Error> {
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
    fn channel(&mut self, id: u64) -> Option<&mut Channel> {
        let mut all = self.list.iter_mut().flatten();
        match &mut all.find(|socket| socket.id == id)?.kind {
            Kind::Channel(channel) => Some(channel),
            _ => None,
        }
    }

    /// Makes both ends of a channel. The second one is for `other`, which can
    /// also have to accept it first.
    fn add_channel(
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

    fn remove(&mut self, id: u64) {
        for place in &mut self.list {
            place.take_if(|socket| socket.id == id);
        }
    }

    /// Sends as much through a channel as there is room for.
    fn send_through(&mut self, id: u64, data: &[u8]) -> Result<usize, Error> {
        let channel = self.channel(id).ok_or(Error::BadArgument)?;
        let other = channel.other.ok_or(Error::Disconnected)?;
        let other = self.channel(other).ok_or(Error::Disconnected)?;
        Ok(other.received.add(data))
    }

    fn connection(&mut self, id: u64, owner: u64) -> Result<&mut Connection, Error> {
        match self.find(id, owner)? {
            Kind::Connection(connection, None) => Ok(connection),
            _ => Err(Error::BadArgument),
        }
    }

    fn kinds(&self) -> impl Iterator<Item = &Kind> {
        self.list.iter().flatten().map(|socket| &socket.kind)
    }

    /// The door with a name, and who has it.
    fn door(&self, name: Text) -> Option<(u64, u64)> {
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

    fn is_listening(&self, port: u16) -> bool {
        self.kinds()
            .any(|kind| matches!(kind, Kind::Listener(other) if *other == port))
    }

    fn has_port(&self, port: u16) -> bool {
        self.kinds()
            .any(|kind| matches!(kind, Kind::Port(other, _) if *other == port))
    }

    fn uses_port(&self, port: u16) -> bool {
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

impl Network {
    fn send_segment(&mut self, from: Ipv4Addr, to: Ipv4Addr, segment: Segment) {
        let card = self.card.unwrap_or_default();
        // If this does not work, it counts as lost, and gets sent again.
        let _ = self.send_ip(to, segment.to_packet((card, from), to));
    }

    /// A port that nothing uses, for something that does not care which.
    fn free_port(&self, is_used: impl Fn(&Sockets, u16) -> bool) -> u16 {
        const FIRST: u16 = 0xC000;
        let start = self.random() as u16;
        let ports = (0..=u16::MAX - FIRST).map(|i| FIRST | start.wrapping_add(i));
        { ports }
            .find(|&port| !is_used(&self.sockets, port))
            .unwrap_or(FIRST)
    }

    pub(super) fn handle_tcp(&mut self, packet: &Received) -> Option<()> {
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
    fn accept(&mut self, packet: &Received, segment: &Segment) -> Option<()> {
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
    pub(super) fn update_sockets(&mut self) {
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

    pub(super) fn deliver_message(&mut self, packet: &Received, ports: (u16, u16), data: &[u8]) {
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

    fn close(&mut self, place: usize) {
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
    pub(super) fn own_address_for(&self, other: Ipv4Addr) -> Result<Ipv4Addr, Error> {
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

/// Puts a message into a buffer with its length, and who it is from. Without enough
/// room, it is lost.
fn add_message(buffer: &mut Buffer, from: Ipv4Addr, port: u16, data: &[u8]) -> bool {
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

/// Looks at a socket until there is a result.
fn wait_for_socket<T>(
    until: u64,
    mut look: impl FnMut(&mut Sockets, u64) -> Result<Option<T>, Error>,
) -> Result<T, Error> {
    let me = task::current_id();
    let mut result = Ok(None);
    wait_until(until, |network| {
        result = look(&mut network.sockets, me);
        !matches!(result, Ok(None))
    });
    result?.ok_or_else(why_not)
}

fn until(timeout: u64) -> u64 {
    timer::milliseconds().saturating_add(timeout)
}

/// Asks another device for a connection, and waits until there is one.
pub fn connect(to: Ipv4Addr, port: u16, timeout: u64) -> Result<u64, Error> {
    if port == 0 || to.is_unspecified() || to.is_multicast() || to.is_broadcast() {
        return Err(Error::BadArgument);
    }
    let until = until(timeout);
    if !to.is_loopback() {
        wait_for_config(until.min(self::until(10_000)))?;
    }
    let id = {
        let mut network = lock();
        let own = network.own_address_for(to)?;
        let own_port = network.free_port(Sockets::uses_port);
        let mut connection = Connection::ask((own, own_port), (to, port), network.random())?;
        if network.tunnel_to(to).is_some() {
            connection.limit_packets(LARGEST_SEGMENT);
        }
        let kind = Kind::Connection(connection, None);
        network.sockets.add(task::current_id(), kind)?
    };
    let result = wait_for_socket(until, |sockets, me| {
        let connection = sockets.connection(id, me)?;
        match connection.problem() {
            Some(problem) => Err(problem),
            None => Ok(connection.is_open().then_some(id)),
        }
    });
    if result.is_err() {
        let _ = close(id);
    }
    result
}

/// Waits for other devices to ask for connections on a port.
pub fn listen(port: u16) -> Result<u64, Error> {
    if port == 0 {
        return Err(Error::BadArgument);
    }
    let mut network = lock();
    if network.sockets.is_listening(port) {
        return Err(Error::AlreadyInUse);
    }
    let me = task::current_id();
    network.sockets.add(me, Kind::Listener(port))
}

/// The same for something that only programs on this device do, so there is no
/// need to look for packets.
fn wait_for_channel<T>(
    until: u64,
    mut look: impl FnMut(&mut Sockets) -> Result<Option<T>, Error>,
) -> Result<T, Error> {
    let mut result = Ok(None);
    task::wait_for(Some(until), || {
        result = look(&mut lock().sockets);
        !matches!(result, Ok(None))
    });
    result?.ok_or_else(why_not)
}

/// Is this one end of a channel, or a door for those, that the program has?
fn is_local(id: u64) -> bool {
    let me = task::current_id();
    let mut network = lock();
    let kind = network.sockets.find(id, me);
    matches!(kind, Ok(Kind::Channel(_) | Kind::Door(_)))
}

/// Makes a channel, and returns the numbers of both ends.
pub fn make_channel() -> Result<(u64, u64), Error> {
    let me = task::current_id();
    lock().sockets.add_channel(me, me, None)
}

/// Lets other programs get a channel to this one with a name.
pub fn offer(name: &str) -> Result<u64, Error> {
    let name = channel_name(name)?;
    let mut network = lock();
    if network.sockets.door(name).is_some() {
        return Err(Error::AlreadyInUse);
    }
    network.sockets.add(task::current_id(), Kind::Door(name))
}

/// Gets a channel to the program that offers this name. It can be used at once,
/// even if the program has not accepted it yet.
pub fn join(name: &str) -> Result<u64, Error> {
    let name = channel_name(name)?;
    let mut network = lock();
    let sockets = &mut network.sockets;
    let (door, owner) = sockets.door(name).ok_or(Error::NotFound)?;
    let is_pending =
        |kind: &&Kind| matches!(kind, Kind::Channel(channel) if channel.door == Some(door));
    if sockets.kinds().filter(is_pending).count() >= MAX_PENDING {
        return Err(Error::Refused);
    }
    let (id, _) = sockets.add_channel(task::current_id(), owner, Some(door))?;
    drop(network);
    task::notify();
    Ok(id)
}

fn channel_name(name: &str) -> Result<Text, Error> {
    let text = Text::new(name.chars());
    // It must not have become a different name.
    let is_same = !name.is_empty() && text.as_str() == name;
    is_same.then_some(text).ok_or(Error::BadName)
}

/// Gives one end of a channel to another program.
pub fn give(id: u64, owner: u64) {
    let mut network = lock();
    let mut all = network.sockets.list.iter_mut().flatten();
    if let Some(socket) = all.find(|socket| socket.id == id) {
        socket.owner = owner;
    }
}

/// The other end of a channel, one end of which this program has.
pub fn other_channel_end(id: u64) -> Result<u64, Error> {
    let mut network = lock();
    match network.sockets.find(id, task::current_id())? {
        Kind::Channel(channel) => channel.other.ok_or(Error::Disconnected),
        _ => Err(Error::BadArgument),
    }
}

/// Is this one end of a channel that the program has?
pub fn is_channel(id: u64) -> bool {
    let mut network = lock();
    let kind = network.sockets.find(id, task::current_id());
    matches!(kind, Ok(Kind::Channel(_)))
}

/// Sends all of the text to a terminal, which any program can do that uses it.
/// Without anyone at the other end, it is lost.
pub fn write_to_terminal(id: u64, mut data: &[u8]) -> Result<(), Error> {
    while !data.is_empty() {
        let count = wait_for_channel(u64::MAX, |sockets| match sockets.send_through(id, data) {
            Ok(0) => Ok(None),
            Ok(count) => Ok(Some(count)),
            Err(_) => Ok(Some(data.len())),
        })?;
        data = &data[count..];
        task::notify();
    }
    Ok(())
}

/// How long a character is in UTF-8, from its first byte.
fn character_length(first: u8) -> usize {
    match first {
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 1,
    }
}

/// Waits for a character from a terminal.
pub fn read_from_terminal(id: u64, until: u64) -> Result<char, Error> {
    let character = wait_for_channel(until, |sockets| {
        let channel = sockets.channel(id).ok_or(Error::Disconnected)?;
        let buffer = &mut channel.received;
        let mut bytes = [0; 4];
        if buffer.len() > 0 {
            buffer.read_at(0, &mut bytes[..1]);
            let length = character_length(bytes[0]);
            if buffer.len() >= length {
                buffer.take(&mut bytes[..length]);
                let text = str::from_utf8(&bytes[..length]).ok();
                let character = text.and_then(|text| text.chars().next());
                return Ok(Some(character.unwrap_or(char::REPLACEMENT_CHARACTER)));
            }
        }
        match channel.other {
            Some(_) => Ok(None),
            None => Err(Error::Disconnected),
        }
    })?;
    task::notify();
    Ok(character)
}

/// Would a program get something from this terminal at once?
pub fn has_terminal_input(id: u64) -> bool {
    let mut network = lock();
    let channel = network.sockets.channel(id);
    channel.is_none_or(|channel| channel.received.len() > 0 || channel.other.is_none())
}

/// Would waiting for something here end at once? That is the case for data, for
/// new connections, and if there cannot be any more of them.
pub fn is_ready(id: u64) -> Result<bool, Error> {
    let me = task::current_id();
    let mut network = lock();
    let sockets = &mut network.sockets;
    let has_pending = match sockets.find(id, me)? {
        Kind::Connection(connection, _) => return Ok(connection.has_input()),
        Kind::Port(_, buffer) | Kind::Tunnel(_, buffer) => return Ok(buffer.len() > 0),
        Kind::Channel(channel) => {
            return Ok(channel.received.len() > 0 || channel.other.is_none());
        }
        Kind::Listener(_) | Kind::Door(_) => sockets.kinds().any(|kind| match kind {
            Kind::Connection(connection, from) => *from == Some(id) && connection.is_open(),
            Kind::Channel(channel) => channel.door == Some(id),
            _ => false,
        }),
    };
    Ok(has_pending)
}

/// Sends all of the data through a channel at once, or fails with `TimedOut` if
/// there is not enough room.
pub fn send_now(id: u64, data: &[u8]) -> Result<(), Error> {
    let me = task::current_id();
    let mut network = lock();
    let sockets = &mut network.sockets;
    let Kind::Channel(channel) = sockets.find(id, me)? else {
        return Err(Error::BadArgument);
    };
    let other = channel.other.ok_or(Error::Disconnected)?;
    let other = sockets.channel(other).ok_or(Error::Disconnected)?;
    if other.received.free() < data.len() {
        return Err(Error::TimedOut);
    }
    other.received.add(data);
    drop(network);
    task::notify();
    Ok(())
}

/// Returns the next connection or channel that came in through a listener or a
/// door.
pub fn accept(listener: u64, timeout: u64) -> Result<u64, Error> {
    if is_local(listener) {
        let me = task::current_id();
        return wait_for_channel(until(timeout), |sockets| {
            if !matches!(sockets.find(listener, me)?, Kind::Door(_)) {
                return Err(Error::BadArgument);
            }
            // The first one that came has the lowest number.
            let waiting = sockets
                .list
                .iter_mut()
                .flatten()
                .filter_map(|socket| match &mut socket.kind {
                    Kind::Channel(channel) if channel.door == Some(listener) => {
                        Some((socket.id, channel))
                    }
                    _ => None,
                });
            Ok(waiting.min_by_key(|(id, _)| *id).map(|(id, channel)| {
                channel.door = None;
                id
            }))
        });
    }
    wait_for_socket(until(timeout), |sockets, me| {
        if !matches!(sockets.find(listener, me)?, Kind::Listener(_)) {
            return Err(Error::BadArgument);
        }
        for socket in sockets.list.iter_mut().flatten() {
            if let Kind::Connection(connection, from @ Some(_)) = &mut socket.kind
                && *from == Some(listener)
                && connection.is_open()
            {
                *from = None;
                return Ok(Some(socket.id));
            }
        }
        // Some may have given up before anyone accepted them.
        for place in &mut sockets.list {
            place.take_if(|socket| {
                matches!(&socket.kind, Kind::Connection(connection, Some(id))
                    if *id == listener && connection.problem().is_some())
            });
        }
        Ok(None)
    })
}

/// Sends at least a part of the data, and returns how much. It waits while there
/// is no room.
pub fn send(id: u64, data: &[u8]) -> Result<usize, Error> {
    if is_local(id) {
        let count = wait_for_channel(u64::MAX, |sockets| {
            let count = sockets.send_through(id, data)?;
            Ok((count > 0 || data.is_empty()).then_some(count))
        })?;
        task::notify();
        return Ok(count);
    }
    let count = wait_for_socket(u64::MAX, |sockets, me| {
        let count = sockets.connection(id, me)?.send(data)?;
        Ok((count > 0 || data.is_empty()).then_some(count))
    })?;
    lock().update();
    Ok(count)
}

/// Waits for data, and returns how much there was. Zero means that the other end
/// has nothing more to send.
pub fn receive(id: u64, data: &mut [u8], timeout: u64) -> Result<usize, Error> {
    if is_local(id) {
        let mut was_full = false;
        let count = wait_for_channel(until(timeout), |sockets| {
            let channel = sockets.channel(id).ok_or(Error::BadArgument)?;
            was_full = channel.received.free() == 0;
            let count = channel.received.take(data);
            let is_over = count > 0 || data.is_empty() || channel.other.is_none();
            Ok(is_over.then_some(count))
        })?;
        if was_full {
            // The other end waits for room.
            task::notify();
        }
        return Ok(count);
    }
    wait_for_socket(until(timeout), |sockets, me| {
        sockets.connection(id, me)?.receive(data)
    })
}

/// The address and port at the other end of a connection.
pub fn other_end(id: u64) -> Result<(Ipv4Addr, u16), Error> {
    let me = task::current_id();
    Ok(lock().sockets.connection(id, me)?.other)
}

/// Opens a port for messages. Zero stands for any that is free. Returns its
/// number as well.
pub fn open_port(port: u16) -> Result<(u64, u16), Error> {
    let me = task::current_id();
    let mut network = lock();
    let port = match port {
        0 => network.free_port(Sockets::has_port),
        port if network.sockets.has_port(port) => return Err(Error::AlreadyInUse),
        port => port,
    };
    let id = network.sockets.add(me, Kind::Port(port, Buffer::new()?))?;
    Ok((id, port))
}

/// Sends a message. Nobody can tell whether it arrives.
pub fn send_message(id: u64, to: (Ipv4Addr, u16), data: &[u8]) -> Result<(), Error> {
    if data.len() <= MAX_MESSAGE && to == (Ipv4Addr::UNSPECIFIED, 0) {
        return tunnel::bring(id, data);
    }
    if data.len() > MAX_MESSAGE || to.1 == 0 || to.0.is_unspecified() {
        return Err(Error::BadArgument);
    }
    if !to.0.is_loopback() {
        wait_for_config(until(5000))?;
    }
    let mut network = lock();
    let Kind::Port(port, _) = network.sockets.find(id, task::current_id())? else {
        return Err(Error::BadArgument);
    };
    let port = *port;
    let from = network.own_address_for(to.0)?;
    let from = (network.card.unwrap_or_default(), from);
    network.send_ip(to.0, Packet::udp(from, to.0, (port, to.1), data))
}

/// Waits for a message, and returns how long it is, and who sent it. What does
/// not fit in the buffer is lost.
pub fn receive_message(
    id: u64,
    data: &mut [u8],
    timeout: u64,
) -> Result<(usize, Ipv4Addr, u16), Error> {
    wait_for_socket(until(timeout), |sockets, me| {
        match sockets.find(id, me)? {
            Kind::Port(_, buffer) | Kind::Tunnel(_, buffer) => Ok(take_message(buffer, data)),
            _ => Err(Error::BadArgument),
        }
    })
}

pub fn close(id: u64) -> Result<(), Error> {
    let me = task::current_id();
    let mut network = lock();
    network.sockets.find(id, me)?;
    let is_it = |socket: &Option<Socket>| socket.as_ref().is_some_and(|socket| socket.id == id);
    if let Some(place) = network.sockets.list.iter().position(is_it) {
        network.close(place);
    }
    Ok(())
}

/// Closes everything that a program has left open.
pub fn close_all(owner: u64) {
    let mut network = lock();
    for place in 0..MAX_SOCKETS {
        let socket = network.sockets.list[place].as_ref();
        if socket.is_some_and(|socket| socket.owner == owner) {
            network.close(place);
        }
    }
}

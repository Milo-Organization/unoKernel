//! What programs use to talk to other devices: connections, places that wait for
//! connections, and ports for single messages.
//!
//! Channels are connections between programs on this device. They work without
//! any network, and instead of a port, whoever waits for them has a name.

mod channels;
mod kinds;
mod packets;
pub use channels::{
    give, has_terminal_input, is_channel, join, make_channel, offer, other_channel_end,
    read_from_terminal, write_to_terminal,
};
use channels::{is_local, wait_for_channel};
pub use kinds::{Kind, Sockets};
use kinds::{MAX_SOCKETS, Socket};
use packets::add_message;
pub use packets::take_message;

use super::buffer::Buffer;
use super::packet::Packet;
use super::tcp::{Connection, Segment};
use super::tunnel::{self, LARGEST_SEGMENT};
use super::{Network, lock, wait_for_config, wait_until, why_not};
use crate::abi::{self, Error};
use crate::cpu::timer;
use crate::process::task;
use core::net::Ipv4Addr;

/// How many connections can wait for a program to accept them.
const MAX_PENDING: usize = 8;
/// The most that fits into a single message.
pub const MAX_MESSAGE: usize = abi::MAX_MESSAGE;

/// Nobody uses it any more, but it is not over yet.
const NOBODY: u64 = 0;

impl Network {
    fn send_segment(&mut self, from: Ipv4Addr, to: Ipv4Addr, segment: Segment) {
        let card = self.card.unwrap_or_default();
        // If this does not work, it counts as lost, and gets sent again.
        let _ = self.send_ip(to, segment.to_packet((card, from), to));
    }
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

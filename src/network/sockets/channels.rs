//! Connections between programs on this device.

use super::{Kind, MAX_PENDING, Sockets};
use crate::abi::Error;
use crate::network::{lock, why_not};
use crate::process::task;
use crate::util::text::Text;

/// The same for something that only programs on this device do, so there is no
/// need to look for packets.
pub(super) fn wait_for_channel<T>(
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
pub(super) fn is_local(id: u64) -> bool {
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

pub(super) fn channel_name(name: &str) -> Result<Text, Error> {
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
pub(super) fn character_length(first: u8) -> usize {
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

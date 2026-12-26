//! Connections, with the protocol TCP. Packets can get lost, or arrive twice or
//! in a different order. This makes sure that programs do not notice.
//!
//! Every byte that goes over a connection has a number. The receiver confirms
//! what it has by telling the number of the byte that it wants next. Whatever is
//! not confirmed in time gets sent again.

mod receive;
mod segment;
mod send;
mod test;
use segment::{CONFIRM, END, PUSH, RESET, START, distance};
pub use segment::{Segment, parse};
pub use test::self_test;

use super::buffer::{Buffer, CAPACITY};
use crate::abi::Error;
use core::net::Ipv4Addr;

/// The most data that fits into a packet.
const LARGEST: u16 = 1460;
/// What everyone can receive, even if they do not say so.
const SMALLEST: u16 = 536;

const FIRST_PATIENCE: u64 = 1000;
const SHORTEST_PATIENCE: u64 = 200;
const LONGEST_PATIENCE: u64 = 30_000;
/// How often to send something again before giving up.
const TRIES: u32 = 8;
/// Closed connections stay for a while, in case the last packet got lost.
const REST: u64 = 5000;
/// How long the other end can take to close its half after we closed ours.
const LONGEST_END: u64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// We asked for a connection.
    Asking,
    /// The other end asked for one, and we agreed.
    Agreeing,
    Open,
}

pub struct Connection {
    /// Our address and port, and those of the other end.
    pub own: (Ipv4Addr, u16),
    pub other: (Ipv4Addr, u16),
    state: State,
    /// Why nothing works any more.
    problem: Option<Error>,

    /// Everything that is not confirmed yet, whether it was sent or not.
    to_send: Buffer,
    /// The number of the first byte in there.
    first: u32,
    /// The number of the next byte to send.
    next: u32,
    /// The highest that `next` has been. It goes back to send things again.
    highest: u32,
    /// How much the other end has room for.
    room: u32,
    /// How much may be on the way at once. This grows for as long as nothing gets
    /// lost, slower once it has reached the limit.
    allowed: u32,
    limit: u32,
    /// The most data that may be in one, in either direction.
    largest: u16,
    packet_size: u32,
    /// How often the other end asked for the same byte again.
    repeated: u32,
    send_first_again: bool,

    /// When to send something again.
    deadline: Option<u64>,
    tries: u32,
    patience: u64,
    /// A byte that was sent once, and when.
    measured: Option<(u32, u64)>,
    /// How long confirmations take on average, and how much that changes.
    average: Option<(u64, u64)>,

    received: Buffer,
    /// The number of the byte that we want next.
    wanted: u32,
    /// Parts that came too early. They are in the buffer already.
    early: [Option<(u32, u32)>; 4],
    must_confirm: bool,
    /// How much room the other end knows about.
    known_room: u16,

    /// We have nothing more to send.
    is_closed: bool,
    /// The other end knows that.
    is_end_confirmed: bool,
    /// The other end has nothing more to send.
    has_other_ended: bool,
    /// When to forget about it.
    until: Option<u64>,
}

impl Connection {
    fn new(
        own: (Ipv4Addr, u16),
        other: (Ipv4Addr, u16),
        random: u32,
        state: State,
    ) -> Result<Self, Error> {
        Ok(Self {
            own,
            other,
            state,
            problem: None,
            to_send: Buffer::new()?,
            first: random,
            next: random,
            highest: random,
            room: 0,
            allowed: 10 * u32::from(LARGEST),
            limit: u32::MAX,
            largest: LARGEST,
            packet_size: SMALLEST.into(),
            repeated: 0,
            send_first_again: false,
            deadline: None,
            tries: 0,
            patience: FIRST_PATIENCE,
            measured: None,
            average: None,
            received: Buffer::new()?,
            wanted: 0,
            early: [None; 4],
            must_confirm: false,
            known_room: 0,
            is_closed: false,
            is_end_confirmed: false,
            has_other_ended: false,
            until: None,
        })
    }

    /// Asks someone else for a connection. The random number keeps old packets
    /// from being taken for new ones.
    pub fn ask(own: (Ipv4Addr, u16), other: (Ipv4Addr, u16), random: u32) -> Result<Self, Error> {
        Self::new(own, other, random, State::Asking)
    }

    /// Agrees to a connection that someone asked for with this packet.
    pub fn agree(
        own: (Ipv4Addr, u16),
        other: (Ipv4Addr, u16),
        random: u32,
        question: &Segment,
    ) -> Result<Self, Error> {
        let mut connection = Self::new(own, other, random, State::Agreeing)?;
        connection.wanted = question.number.wrapping_add(1);
        connection.learn_from_start(question);
        Ok(connection)
    }

    /// For networks that only let smaller packets through.
    pub fn limit_packets(&mut self, largest: u16) {
        self.largest = self.largest.min(largest);
        self.packet_size = self.packet_size.min(largest.into());
    }

    fn learn_from_start(&mut self, start: &Segment) {
        let size = start.largest.unwrap_or(SMALLEST).clamp(64, self.largest);
        self.packet_size = size.into();
        self.allowed = 10 * self.packet_size;
        self.room = start.room.into();
    }

    pub fn is_open(&self) -> bool {
        self.state == State::Open && self.problem.is_none()
    }

    pub fn problem(&self) -> Option<Error> {
        self.problem
    }

    /// Takes data to send, as much as there is room for.
    pub fn send(&mut self, data: &[u8]) -> Result<usize, Error> {
        match self.problem {
            Some(problem) => Err(problem),
            None if self.is_closed => Err(Error::Disconnected),
            None => Ok(self.to_send.add(data)),
        }
    }

    /// Returns data that came in, or nothing if there is none yet. After the end
    /// it always returns zero bytes.
    pub fn receive(&mut self, data: &mut [u8]) -> Result<Option<usize>, Error> {
        let count = self.received.take(data);
        if count > 0 {
            // The other end may wait for more room.
            if self.known_room < LARGEST && self.own_room() >= CAPACITY as u16 / 4 {
                self.must_confirm = true;
            }
            return Ok(Some(count));
        }
        match self.problem {
            _ if self.has_other_ended || data.is_empty() => Ok(Some(0)),
            Some(problem) => Err(problem),
            None => Ok(None),
        }
    }

    /// Would `receive` return something?
    pub fn has_input(&self) -> bool {
        self.received.len() > 0 || self.has_other_ended || self.problem.is_some()
    }

    /// Nothing more will be sent after what is in the buffer.
    pub fn close(&mut self, now: u64) {
        if !self.is_closed {
            self.is_closed = true;
            self.until = Some(now + LONGEST_END);
        }
    }

    /// Forgets data that nobody is going to read.
    pub fn discard_received(&mut self) {
        self.received.remove(self.received.len());
        if self.known_room < LARGEST {
            self.must_confirm = true;
        }
    }

    /// Has everything arrived, in both directions, and does the other end know?
    pub fn is_done(&self) -> bool {
        self.is_end_confirmed && self.has_other_ended && !self.must_confirm
    }

    /// Gives the memory for data back, once it is done and nobody reads the rest.
    pub fn release_memory(&mut self) {
        self.to_send.release();
        self.received.release();
    }

    /// Can it be forgotten? This is only for closed ones.
    pub fn is_over(&self, now: u64) -> bool {
        self.problem.is_some()
            || self.state == State::Asking
            || self.until.is_some_and(|until| now >= until)
    }

    pub fn fail(&mut self, problem: Error) {
        self.problem.get_or_insert(problem);
        self.deadline = None;
    }

    fn own_room(&self) -> u16 {
        self.received.free().min(u16::MAX.into()) as u16
    }
}

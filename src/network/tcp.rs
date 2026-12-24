//! Connections, with the protocol TCP. Packets can get lost, or arrive twice or
//! in a different order. This makes sure that programs do not notice.
//!
//! Every byte that goes over a connection has a number. The receiver confirms
//! what it has by telling the number of the byte that it wants next. Whatever is
//! not confirmed in time gets sent again.

use super::buffer::{Buffer, CAPACITY};
use super::packet::{Packet, Received, TCP, checksum, u16_at, u32_at};
use crate::abi::Error;
use crate::drivers::network::HardwareAddress;
use core::net::Ipv4Addr;

const HEADER: usize = 20;
/// The most data that fits into a packet.
const LARGEST: u16 = 1460;
/// What everyone can receive, even if they do not say so.
const SMALLEST: u16 = 536;

// Flags.
const END: u8 = 1 << 0;
const START: u8 = 1 << 1;
const RESET: u8 = 1 << 2;
const PUSH: u8 = 1 << 3;
const CONFIRM: u8 = 1 << 4;

const FIRST_PATIENCE: u64 = 1000;
const SHORTEST_PATIENCE: u64 = 200;
const LONGEST_PATIENCE: u64 = 30_000;
/// How often to send something again before giving up.
const TRIES: u32 = 8;
/// Closed connections stay for a while, in case the last packet got lost.
const REST: u64 = 5000;
/// How long the other end can take to close its half after we closed ours.
const LONGEST_END: u64 = 60_000;

/// What is in a packet, without the addresses.
#[derive(Clone, Copy, Debug)]
pub struct Segment<'a> {
    pub ports: (u16, u16),
    /// The number of the first byte.
    number: u32,
    /// The number of the byte that the sender wants next.
    confirmed: u32,
    flags: u8,
    /// How much room the sender has.
    room: u16,
    /// The largest packet that the sender can receive.
    largest: Option<u16>,
    data: &'a [u8],
}

impl Segment<'_> {
    /// Is it the first packet of a new connection?
    pub fn is_start(&self) -> bool {
        self.flags & (START | CONFIRM | RESET) == START
    }

    /// How many numbers it takes up. The start and the end have one as well.
    fn length(&self) -> u32 {
        let marks = (self.flags & START != 0) as u32 + (self.flags & END != 0) as u32;
        self.data.len() as u32 + marks
    }

    /// Tells the sender that there is no such connection.
    pub fn refusal(&self) -> Option<Segment<'static>> {
        let (number, confirmed, flags) = if self.flags & CONFIRM != 0 {
            (self.confirmed, 0, RESET)
        } else {
            let end = self.number.wrapping_add(self.length());
            (0, end, RESET | CONFIRM)
        };
        (self.flags & RESET == 0).then_some(Segment {
            ports: (self.ports.1, self.ports.0),
            number,
            confirmed,
            flags,
            room: 0,
            largest: None,
            data: &[],
        })
    }

    pub fn to_packet(self, from: (HardwareAddress, Ipv4Addr), to: Ipv4Addr) -> Packet {
        let mut header = [0; HEADER + 4];
        header[..2].copy_from_slice(&self.ports.0.to_be_bytes());
        header[2..4].copy_from_slice(&self.ports.1.to_be_bytes());
        header[4..8].copy_from_slice(&self.number.to_be_bytes());
        header[8..12].copy_from_slice(&self.confirmed.to_be_bytes());
        header[13] = self.flags;
        header[14..16].copy_from_slice(&self.room.to_be_bytes());
        let mut length = HEADER;
        if let Some(largest) = self.largest {
            header[20..22].copy_from_slice(&[2, 4]);
            header[22..24].copy_from_slice(&largest.to_be_bytes());
            length += 4;
        }
        header[12] = ((length / 4) << 4) as u8;
        let header = &mut header[..length];
        let [high, low] = ((length + self.data.len()) as u16).to_be_bytes();
        let start = [0, TCP, high, low];
        let sum = checksum([&from.1.octets(), &to.octets(), &start, header, self.data]);
        header[16..18].copy_from_slice(&sum.to_be_bytes());
        Packet::ip_with_header(from, to, TCP, header, self.data)
    }
}

/// Reads a packet, unless it is damaged.
pub fn parse<'a>(packet: &Received<'a>) -> Option<Segment<'a>> {
    let content = packet.content;
    let [high, low] = u16::try_from(content.len()).ok()?.to_be_bytes();
    let start = [0, TCP, high, low];
    let (from, to) = (packet.from.octets(), packet.to.octets());
    if checksum([&from, &to, &start, content]) != 0 {
        return None;
    }
    let header_length = usize::from(*content.get(12)? >> 4) * 4;
    let mut options = content.get(HEADER..header_length)?;
    let mut largest = None;
    while let [kind, rest @ ..] = options {
        options = match (kind, rest) {
            (0, _) => break,
            (1, rest) => rest,
            (_, [length, ..]) => {
                if (*kind, *length) == (2, 4) {
                    largest = u16_at(rest, 1);
                }
                options.get(usize::from(*length).max(2)..)?
            }
            _ => break,
        };
    }
    Some(Segment {
        ports: (u16_at(content, 0)?, u16_at(content, 2)?),
        number: u32_at(content, 4)?,
        confirmed: u32_at(content, 8)?,
        flags: *content.get(13)?,
        room: u16_at(content, 14)?,
        largest,
        data: &content[header_length..],
    })
}

/// How far a number is behind another one. They start over at zero, so half of
/// all numbers count as being before.
fn distance(from: u32, to: u32) -> i32 {
    to.wrapping_sub(from) as i32
}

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

    fn segment(&self, number: u32, flags: u8, data: &'static [u8]) -> Segment<'static> {
        Segment {
            ports: (self.own.1, self.other.1),
            number,
            confirmed: self.wanted,
            flags: flags | CONFIRM,
            room: self.own_room(),
            largest: None,
            data,
        }
    }

    /// Tells the other end that the connection is broken.
    pub fn reset(&self) -> Option<Segment<'static>> {
        let is_needed = self.problem.is_none() && self.state != State::Asking;
        is_needed.then(|| self.segment(self.next, RESET, &[]))
    }

    /// Sends everything that may go out now.
    pub fn go_on(&mut self, now: u64, mut send: impl FnMut(Segment)) {
        if self.problem.is_some() {
            return;
        }
        if self.deadline.is_some_and(|deadline| now >= deadline) {
            self.give_up_waiting();
            if self.problem.is_some() {
                return;
            }
        }
        if self.state != State::Open {
            if self.next == self.first {
                let mut segment = self.segment(self.first, START, &[]);
                if self.state == State::Asking {
                    (segment.flags, segment.confirmed) = (START, 0);
                }
                segment.largest = Some(self.largest);
                self.known_room = segment.room;
                send(segment);
                self.count_sent(1, now);
            }
            return;
        }

        if core::mem::take(&mut self.send_first_again) && self.to_send.len() > 0 {
            let size = self.to_send.len().min(self.packet_size as usize);
            self.send_data(0, size, &mut send);
        }
        let end = self.first.wrapping_add(self.to_send.len() as u32);
        while distance(self.next, end) > 0 {
            let on_the_way = self.next.wrapping_sub(self.first);
            let left = end.wrapping_sub(self.next);
            let mut may_send = self.room.min(self.allowed).saturating_sub(on_the_way);
            if self.room == 0 && self.tries > 0 && on_the_way == 0 {
                // Only an answer to this can tell whether there is room again.
                may_send = 1;
            }
            let size = left.min(may_send).min(self.packet_size);
            // Many small packets would be a waste, so wait for more room.
            if size == 0 || (size < left.min(self.packet_size) && on_the_way > 0) {
                break;
            }
            self.send_data(on_the_way as usize, size as usize, &mut send);
            if self.next == self.highest {
                self.measured.get_or_insert((self.next, now));
            }
            self.count_sent(size, now);
        }
        if self.is_closed && !self.is_end_confirmed && self.next == end {
            send(self.segment(end, END, &[]));
            self.must_confirm = false;
            self.count_sent(1, now);
        }
        if self.to_send.len() > 0 && self.deadline.is_none() {
            // The other end has no room. Its message about that can get lost.
            self.deadline = Some(now + self.patience);
        }
        if core::mem::take(&mut self.must_confirm) {
            self.known_room = self.own_room();
            send(self.segment(self.highest, 0, &[]));
        }
    }

    fn send_data(&mut self, offset: usize, size: usize, send: &mut impl FnMut(Segment)) {
        let mut data = [0; LARGEST as usize];
        let data = &mut data[..size];
        self.to_send.read_at(offset, data);
        let number = self.first.wrapping_add(offset as u32);
        let is_last = offset + size == self.to_send.len();
        let flags = if is_last { PUSH } else { 0 };
        let segment = self.segment(number, flags, &[]);
        self.known_room = segment.room;
        self.must_confirm = false;
        send(Segment { data, ..segment });
    }

    fn count_sent(&mut self, count: u32, now: u64) {
        self.next = self.next.wrapping_add(count);
        if distance(self.highest, self.next) > 0 {
            self.highest = self.next;
        }
        self.deadline.get_or_insert(now + self.patience);
    }

    /// Nothing was confirmed for too long, so start again at the first byte.
    fn give_up_waiting(&mut self) {
        self.tries += 1;
        self.deadline = None;
        if self.tries > TRIES {
            self.fail(if self.state == State::Open {
                Error::Disconnected
            } else {
                Error::TimedOut
            });
            return;
        }
        self.patience = (self.patience * 2).min(LONGEST_PATIENCE);
        let on_the_way = self.highest.wrapping_sub(self.first);
        self.limit = (on_the_way / 2).max(2 * self.packet_size);
        self.allowed = self.packet_size;
        self.next = self.first;
        self.measured = None;
        self.repeated = 0;
    }

    /// Handles a packet from the other end.
    pub fn handle(&mut self, segment: &Segment, now: u64) {
        if self.problem.is_some() {
            return;
        }
        if self.state == State::Asking {
            self.handle_answer(segment);
            return;
        }
        let start = distance(self.wanted, segment.number);
        let end = start.saturating_add(segment.length() as i32);
        if segment.flags & RESET != 0 {
            if start == 0 {
                self.fail(Error::Disconnected);
            }
            return;
        }
        let is_old = start < 0 && end <= 0;
        if is_old || start > self.received.free() as i32 {
            // The other end does not know yet that this is here already.
            self.must_confirm = true;
            if self.state == State::Agreeing && segment.is_start() {
                self.next = self.first;
            }
            // What it confirms still counts.
            if segment.flags & START != 0 {
                return;
            }
        }
        if segment.flags & START != 0 || segment.flags & CONFIRM == 0 {
            return;
        }
        self.handle_confirmation(segment, now);
        if self.state == State::Open && !is_old {
            self.handle_data(segment, start);
        }
        if self.is_end_confirmed && self.has_other_ended {
            let rest = now + REST;
            self.until = Some(self.until.map_or(rest, |until| until.min(rest)));
        }
    }

    /// The other end answers whether it wants a connection.
    fn handle_answer(&mut self, segment: &Segment) {
        let is_ours =
            segment.flags & CONFIRM != 0 && segment.confirmed == self.first.wrapping_add(1);
        if !is_ours {
            return;
        }
        if segment.flags & RESET != 0 {
            self.fail(Error::Refused);
        } else if segment.flags & START != 0 {
            self.wanted = segment.number.wrapping_add(1);
            self.learn_from_start(segment);
            self.open();
            self.must_confirm = true;
        }
    }

    fn open(&mut self) {
        self.state = State::Open;
        self.first = self.first.wrapping_add(1);
        (self.next, self.highest) = (self.first, self.first);
        (self.deadline, self.tries) = (None, 0);
        self.patience = FIRST_PATIENCE;
    }

    fn handle_confirmation(&mut self, segment: &Segment, now: u64) {
        let confirmed = segment.confirmed;
        if self.state == State::Agreeing {
            if confirmed != self.first.wrapping_add(1) {
                return;
            }
            self.open();
            self.room = segment.room.into();
            return;
        }
        let count = distance(self.first, confirmed);
        if count < 0 || distance(confirmed, self.highest) < 0 {
            return;
        }
        let old_room = core::mem::replace(&mut self.room, segment.room.into());
        // It answers, so it is still there.
        self.tries = 0;
        if count == 0 {
            let is_waiting = self.highest != self.first;
            if is_waiting && segment.length() == 0 && self.room == old_room && self.room > 0 {
                self.count_repetition();
            }
            return;
        }

        let count = count as u32;
        let data = count.min(self.to_send.len() as u32);
        self.to_send.remove(data as usize);
        self.is_end_confirmed |= count > data;
        self.first = confirmed;
        if distance(self.next, confirmed) > 0 {
            self.next = confirmed;
        }
        self.repeated = 0;
        if let Some((_, sent)) = self
            .measured
            .take_if(|(number, _)| distance(*number, confirmed) > 0)
        {
            self.learn_time(now - sent);
        }
        let growth = if self.allowed < self.limit {
            count.min(self.packet_size)
        } else {
            (self.packet_size * self.packet_size / self.allowed).max(1)
        };
        self.allowed = (self.allowed + growth).min(CAPACITY as u32);
        let is_waiting = self.highest != self.first;
        self.deadline = is_waiting.then_some(now + self.patience);
    }

    /// The other end gets newer packets, but one before them is missing.
    fn count_repetition(&mut self) {
        self.repeated += 1;
        if self.repeated == 3 {
            let on_the_way = self.highest.wrapping_sub(self.first);
            self.limit = (on_the_way / 2).max(2 * self.packet_size);
            self.allowed = self.limit;
            self.send_first_again = true;
            self.measured = None;
        }
    }

    fn learn_time(&mut self, time: u64) {
        let (average, change) = match self.average {
            None => (time, time / 2),
            Some((average, change)) => (
                (average * 7 + time) / 8,
                (change * 3 + average.abs_diff(time)) / 4,
            ),
        };
        self.average = Some((average, change));
        self.patience = (average + 4 * change).clamp(SHORTEST_PATIENCE, LONGEST_PATIENCE);
    }

    /// Puts data where it belongs. It starts at `start`, counted from the byte
    /// that we want next.
    fn handle_data(&mut self, segment: &Segment, start: i32) {
        // The first part can be here already.
        let known = (-start).max(0) as usize;
        let data = segment.data.get(known..).unwrap_or(&[]);
        let offset = start.max(0) as usize;
        let count = data.len().min(self.received.free().saturating_sub(offset));
        if count > 0 {
            let place = self.received.len() + offset;
            self.received.write_at(place, &data[..count]);
            let number = self.wanted.wrapping_add(offset as u32);
            self.add_part(number, number.wrapping_add(count as u32));
        }
        if segment.length() > 0 {
            self.must_confirm = true;
        }
        let end = segment.number.wrapping_add(segment.data.len() as u32);
        if segment.flags & END != 0 && end == self.wanted && !self.has_other_ended {
            self.wanted = self.wanted.wrapping_add(1);
            self.has_other_ended = true;
        }
    }

    /// Notes that the bytes with these numbers are in the buffer.
    fn add_part(&mut self, start: u32, end: u32) {
        if start != self.wanted {
            // Join it with a part that it touches. If there are too many parts,
            // this one has to come again.
            let mut part = (start, end);
            for place in &mut self.early {
                if let Some(other) = *place
                    && distance(other.0, part.1) >= 0
                    && distance(part.0, other.1) >= 0
                {
                    if distance(other.0, part.0) > 0 {
                        part.0 = other.0;
                    }
                    if distance(part.1, other.1) > 0 {
                        part.1 = other.1;
                    }
                    *place = None;
                }
            }
            if let Some(place) = self.early.iter_mut().find(|place| place.is_none()) {
                *place = Some(part);
            }
            return;
        }
        self.advance(end);
        // This can make parts fit that came too early.
        while let Some((_, end)) = self
            .early
            .iter_mut()
            .find_map(|place| place.take_if(|part| distance(part.0, self.wanted) >= 0))
        {
            if distance(self.wanted, end) > 0 {
                self.advance(end);
            }
        }
    }

    fn advance(&mut self, end: u32) {
        self.received.extend(end.wrapping_sub(self.wanted) as usize);
        self.wanted = end;
    }
}

/// Connects two ends without a network between them, but with one that loses
/// packets and mixes them up.
pub fn self_test() {
    use crate::util::sync::SpinLock;

    const SIZE: u32 = 300_000;
    const QUEUE: usize = 64;
    /// These are too big for a stack.
    static QUEUES: SpinLock<[[Packet; QUEUE]; 2]> =
        SpinLock::new([const { [const { Packet::EMPTY }; QUEUE] }; 2]);

    let mut queues = QUEUES.lock();
    let addresses = [Ipv4Addr::new(10, 0, 0, 1), Ipv4Addr::new(10, 0, 0, 2)];
    let (own, other) = ((addresses[0], 1000), (addresses[1], 80));
    // How many of 100 packets get lost, and how many go to the wrong place.
    for (lost, mixed) in [(0, 0), (0, 30), (10, 0), (10, 20)] {
        let mut lengths = [0; 2];
        let mut random = 12345u32;
        let mut chance = |percent: u32| {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12345);
            random >> 16 & 0x7FFF < percent * 0x8000 / 100
        };
        // Close to the point where numbers start over.
        let asking = Connection::ask(own, other, u32::MAX - 1000).expect("there is memory");
        let mut ends = [Some(asking), None];
        let (mut sent, mut received) = (0u32, 0u32);
        let byte = |number: u32| (number % 253) as u8;
        let mut now = 0;
        loop {
            now += 5;
            assert!(now < 3_000_000, "{lost} and {mixed} take forever");
            for side in 0..2 {
                // Take everything from the queue, in some order.
                let count = core::mem::take(&mut lengths[side]);
                for i in 0..count {
                    if chance(mixed) && i + 1 < count {
                        queues[side].swap(i, i + 1);
                    }
                    if chance(lost) {
                        continue;
                    }
                    let packet = &queues[side][i];
                    let ip = super::packet::parse_ip(&packet.as_slice()[14..]);
                    let ip = ip.expect("it is not damaged");
                    let segment = parse(&ip).expect("it is not damaged");
                    if ends[side].is_none() {
                        assert!(segment.is_start());
                        let new = Connection::agree(other, own, 77, &segment);
                        ends[side] = Some(new.expect("there is memory"));
                    } else if let Some(end) = &mut ends[side] {
                        end.handle(&segment, now);
                    }
                }
                let Some(end) = &mut ends[side] else {
                    continue;
                };
                assert_eq!(end.problem(), None, "{lost} and {mixed}");
                if side == 0 && end.is_open() {
                    let mut data = [0; 700];
                    for (byte_at, number) in data.iter_mut().zip(sent..SIZE) {
                        *byte_at = byte(number);
                    }
                    let left = data.len().min((SIZE - sent) as usize);
                    if left > 0 {
                        sent += end.send(&data[..left]).expect("it is open") as u32;
                    } else {
                        end.close(now);
                    }
                } else if side == 1 && (end.received.len() > 40_000 || now % 200 == 0) {
                    // It is slow, so that the other one runs out of room.
                    let mut data = [0; 900];
                    while let Ok(Some(count)) = end.receive(&mut data) {
                        for &value in &data[..count] {
                            assert_eq!(value, byte(received), "at {received}");
                            received += 1;
                        }
                        if count == 0 {
                            end.close(now);
                            break;
                        }
                    }
                }
                let from = ([2; 6], addresses[side]);
                let (queue, length) = (&mut queues[1 - side], &mut lengths[1 - side]);
                end.go_on(now, |segment| {
                    if *length < QUEUE {
                        queue[*length] = segment.to_packet(from, addresses[1 - side]);
                        *length += 1;
                    }
                });
            }
            let is_over = |end: &Option<Connection>| {
                end.as_ref()
                    .is_some_and(|end| end.is_closed && end.is_end_confirmed)
            };
            if ends.iter().all(is_over) {
                break;
            }
        }
        assert_eq!((sent, received), (SIZE, SIZE));
    }

    // Nobody answers.
    let mut lonely = Connection::ask(own, other, 5).expect("there is memory");
    let mut count = 0;
    for now in (0..400_000).step_by(100) {
        lonely.go_on(now, |_| count += 1);
    }
    assert_eq!(
        (lonely.problem(), count),
        (Some(Error::TimedOut), TRIES + 1)
    );
    // Someone says no.
    let mut refused = Connection::ask(own, other, 5).expect("there is memory");
    let mut refusal = None;
    refused.go_on(0, |segment| refusal = segment.refusal());
    let mut refusal = refusal.expect("the question can be refused");
    refusal.confirmed += 1;
    refused.handle(&refusal, 1);
    assert_eq!(refused.problem(), None, "that was not for this question");
    refusal.confirmed -= 1;
    refused.handle(&refusal, 1);
    assert_eq!(refused.problem(), Some(Error::Refused));
}

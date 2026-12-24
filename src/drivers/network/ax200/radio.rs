//! What a Wi-Fi card is for: searches, joins networks, and moves packets.

use super::lists::{FIRST_PART, Message, SEND_COUNT};
use super::messages::{self, Action, StationChange, Timing};
use super::registers::{Bus, FILLED_TO_SEND};
use super::{Card, Known, MAX_KEPT, MAX_SENDING, PACKET_SIZE, PACKETS, Search};
use crate::cpu::timer;
use crate::drivers::network::{HardwareAddress, RADIO_CAPACITY, Radio, Target};

/// What the first byte of a packet says about it.
const BEACON: u8 = 0x80;
const KIND: u8 = 0b1100;
const IS_DATA: u8 = 0b1000;
const IS_CONTROL: u8 = 0b0100;
const HAS_PRIORITY: u8 = 1 << 7;

const HEADER: usize = 24;

fn header_length(first: u8) -> usize {
    if first & KIND == IS_DATA && first & HAS_PRIORITY != 0 {
        HEADER + 2
    } else {
        HEADER
    }
}

/// Finds out what a beacon says about time.
fn read_timing(beacon: &[u8], received: u32) -> Option<Timing> {
    const SLEEPERS: u8 = 5;
    const ELEMENTS: usize = HEADER + 12;

    let time = u64::from_le_bytes(beacon.get(HEADER..HEADER + 8)?.try_into().ok()?);
    let mut rest = beacon.get(ELEMENTS..)?;
    let (mut count, mut period) = (0, 1);
    while let [kind, length, content @ ..] = rest {
        let (content, next) = content.split_at_checked(usize::from(*length))?;
        if let (SLEEPERS, [now, all, ..]) = (*kind, content) {
            (count, period) = (*now, *all);
        }
        rest = next;
    }
    Some(Timing {
        received,
        time,
        count,
        period,
    })
}

impl<B: Bus> Card<B> {
    /// Does the card know that the access point let us in?
    pub fn is_joined(&self) -> bool {
        self.known.joined
    }

    /// Copies a packet that came in, and returns its length. Damaged ones have
    /// none.
    fn read_packet(
        &mut self,
        message: &Message,
        buffer: &mut [u8; RADIO_CAPACITY],
    ) -> Option<usize> {
        /// The description that comes before the packet.
        const DESCRIPTION: usize = 48;
        const IS_COMPLETE: u32 = 0b11;
        const ENCRYPTION: u32 = 0b111 << 8;
        const CCMP: u32 = 0b010 << 8;
        const HAS_PADDING: u8 = 1 << 5;
        const PADDING: usize = 2;

        let number = |offset| self.received.number(message, offset);
        let [low, high, _, flags] = number(0).to_le_bytes();
        let state = number(12);
        let [first, second, ..] = number(32).to_le_bytes();
        let time = number(36);
        let kind = number(DESCRIPTION) as u8;
        // The card moves the content to a multiple of four.
        let padding = if flags & HAS_PADDING != 0 { PADDING } else { 0 };
        let length = usize::from(u16::from_le_bytes([low, high])).checked_sub(padding)?;
        let is_fine = state & IS_COMPLETE == IS_COMPLETE
            && (HEADER + 4..=RADIO_CAPACITY).contains(&length)
            && DESCRIPTION + length + padding <= message.length;
        if !is_fine || kind & KIND == IS_CONTROL {
            return None;
        }
        let is_ccmp = state & ENCRYPTION == CCMP;
        let front = header_length(kind) + if is_ccmp { 8 } else { 0 };
        let (front, rest) = buffer[..length].split_at_mut(front.min(length));
        self.received.copy(message, DESCRIPTION, front);
        let rest_start = DESCRIPTION + front.len() + padding;
        self.received.copy(message, rest_start, rest);
        // Each antenna has its own number, which is zero if it heard nothing.
        let strengths = [first, second].into_iter().filter(|&strength| strength > 0);
        self.signal = -(strengths.min().unwrap_or(0).min(127) as i8);

        if let Some(target) = &self.target
            && buffer[0] == BEACON
            && buffer[16..22] == target.address
            && let Some(timing) = read_timing(&buffer[..length], time)
        {
            self.timing = Some(timing);
        }
        Some(length)
    }

    /// Keeps a packet for later. If there are too many, it is lost, but whoever
    /// sent it will notice that.
    pub(super) fn keep(&mut self, message: &Message) {
        if self.kept_count == MAX_KEPT {
            return;
        }
        let mut buffer = [0; RADIO_CAPACITY];
        if let Some(length) = self.read_packet(message, &mut buffer) {
            let place = (self.first_kept + self.kept_count) % MAX_KEPT;
            self.kept
                .write_bytes(place * PACKET_SIZE, &buffer[..length]);
            self.kept_lengths[place] = length;
            self.kept_count += 1;
        }
    }

    fn try_to_search(&mut self) -> Result<(), &'static str> {
        const PATIENCE: u64 = 20_000;

        let (own, channels) = (self.address, self.channels);
        let channels = &channels[..self.channel_count];
        self.search = Search::Running {
            until: timer::milliseconds() + PATIENCE,
        };
        self.order(messages::SEARCH, |m| messages::search(m, own, channels))
    }

    fn end_search(&mut self) -> Result<(), &'static str> {
        if self.search != Search::None {
            self.order(messages::END_SEARCH, |m| {
                m.skip(8);
            })?;
            // It says that it ended even now. Without that, go on anyway.
            if self.search != Search::None {
                let _ = self.wait_until(200, |card, _| card.search == Search::None);
            }
            self.search = Search::None;
        }
        Ok(())
    }

    /// Orders whose answer is a number that says how it went.
    fn order_checked(
        &mut self,
        kind: messages::Kind,
        expected: u32,
        fill: impl FnOnce(&mut messages::Content),
    ) -> Result<(), &'static str> {
        self.order(kind, fill)?;
        if self.answer_number(0) & 0xFF == expected {
            Ok(())
        } else {
            crate::println!(
                "wi-fi: message {}:{:#x} did not work, {:#x}",
                kind.0,
                kind.1,
                self.answer_number(0)
            );
            Err(self.fail("it cannot do what it should"))
        }
    }

    fn change_station(&mut self, change: StationChange) -> Result<(), &'static str> {
        const SUCCESS: u32 = 1;
        self.order_checked(messages::CHANGE_STATION, SUCCESS, |m| {
            messages::change_station(m, change);
        })
    }

    fn change_binding(&mut self, action: Action) -> Result<(), &'static str> {
        self.order_checked(messages::CHANGE_BINDING, 0, |m| {
            messages::change_binding(m, action);
        })
    }

    fn try_to_prepare(&mut self, target: Target) -> Result<(), &'static str> {
        self.end_search()?;
        self.forget()?;
        self.target = Some(target);
        let own = self.address;

        self.order(messages::CHANGE_CHANNEL, |m| {
            messages::change_channel(m, Action::Add, target.channel);
        })?;
        self.known.channel = true;
        self.order(messages::SET_RECEIVERS, messages::set_receivers)?;
        self.order(messages::CHANGE_MAC, |m| {
            messages::change_mac(m, Action::Add, own, &target, None);
        })?;
        self.known.mac = true;
        self.change_binding(Action::Add)?;
        self.known.binding = true;
        self.change_station(StationChange::Add(target.address))?;
        self.known.station = true;

        self.packets.clear();
        self.packet_sizes.clear();
        self.first_sending = 0;
        let (sizes, list) = (self.packet_sizes.address(), self.packets.address());
        self.order(messages::CHANGE_QUEUE, |m| {
            messages::add_queue(m, sizes, list);
        })?;
        // It says which number the queue has, and where it starts.
        let queue = (self.answer_number(0) as u16, self.answer_number(4) as u16);
        if queue != (PACKETS.into(), 0) {
            crate::println!("wi-fi: the queue is {}, from {}", queue.0, queue.1);
            return Err(self.fail("it cannot do what it should"));
        }
        self.known.queue = true;
        // The card says when this is over, which could be at once.
        self.known.protection = true;
        self.order(messages::PROTECT, |m| {
            messages::protect(m, Action::Add, target.interval);
        })
    }

    /// Tells the card that the access point let us in. That has to wait for a
    /// beacon, because the card wants to know when the next one comes.
    fn try_to_join(&mut self) -> Result<(), &'static str> {
        let (Some(target), Some(number), Some(timing)) = (self.target, self.number, self.timing)
        else {
            return Ok(());
        };
        if self.known.joined || !self.known.queue {
            return Ok(());
        }
        let own = self.address;
        self.change_station(StationChange::Update)?;
        self.known.joined = true;
        self.order(messages::CHANGE_MAC, |m| {
            let joined = Some((number, timing));
            messages::change_mac(m, Action::Modify, own, &target, joined);
        })?;
        self.order(messages::SET_FIFO, |m| messages::set_fifo(m, true))?;
        self.order(messages::SET_GROUP_FILTER, |m| {
            messages::set_group_filter(m, target.address);
        })?;
        self.order(messages::SET_POWER, messages::set_power)?;
        self.order(messages::SET_MAC_POWER, |m| {
            messages::set_mac_power(m, target.interval, timing.period);
        })?;
        self.order(messages::SET_RATES, |m| {
            messages::set_rates(m, target.channel);
        })
    }

    fn flush(&mut self) -> Result<(), &'static str> {
        self.change_station(StationChange::Drain(true))?;
        self.order(messages::FLUSH, messages::flush)?;
        self.change_station(StationChange::Drain(false))
    }

    /// Makes the card forget about the access point, in the opposite order.
    fn forget(&mut self) -> Result<(), &'static str> {
        let own = self.address;
        if let Some(target) = self.target.take() {
            if self.known.queue {
                // The last packet could be the one that says goodbye.
                let is_sent = |card: &Self| card.first_sending == card.packets.next;
                if !is_sent(self) {
                    let _ = self.wait_until(50, |card, _| is_sent(card));
                }
            }
            if self.known.joined {
                self.flush()?;
                self.order(messages::SET_FIFO, |m| messages::set_fifo(m, false))?;
                self.order(messages::SET_BEACON_FILTER, messages::set_beacon_filter)?;
                self.order(messages::CHANGE_MAC, |m| {
                    messages::change_mac(m, Action::Modify, own, &target, None);
                })?;
            }
            if self.known.protection {
                self.order(messages::PROTECT, |m| {
                    messages::protect(m, Action::Remove, 0);
                })?;
            }
            if self.known.station {
                self.flush()?;
                if self.known.queue {
                    self.order(messages::CHANGE_QUEUE, messages::remove_queue)?;
                }
                self.order(messages::REMOVE_STATION, |m| {
                    m.u32(0);
                })?;
            }
            if self.known.binding {
                self.change_binding(Action::Remove)?;
            }
            if self.known.mac {
                self.order(messages::CHANGE_MAC, |m| {
                    messages::change_mac(m, Action::Remove, own, &target, None);
                })?;
            }
            if self.known.channel {
                self.order(messages::CHANGE_CHANNEL, |m| {
                    messages::change_channel(m, Action::Remove, target.channel);
                })?;
            }
        }
        self.known = Known::default();
        (self.number, self.timing) = (None, None);
        (self.packets.next, self.first_sending) = (0, 0);
        Ok(())
    }
}

/// Every problem ends up in `Card::problem`, so nothing here has to return it.
impl<B: Bus> Radio for Card<B> {
    fn address(&self) -> HardwareAddress {
        self.address
    }

    fn problem(&self) -> Option<&'static str> {
        self.problem
    }

    fn search(&mut self) {
        if self.problem.is_none() && self.search == Search::None {
            let _ = self.try_to_search();
        }
    }

    fn is_searching(&mut self) -> bool {
        match self.search {
            Search::Running { until } if self.problem.is_none() => {
                if timer::milliseconds() > until {
                    let _ = self.end_search();
                }
                self.search != Search::None
            }
            _ => false,
        }
    }

    fn prepare(&mut self, target: Target) -> bool {
        self.try_to_prepare(target).is_ok()
    }

    fn join(&mut self, number: u16) {
        self.number = Some(number);
        let _ = self.try_to_join();
    }

    fn leave(&mut self) {
        if self.problem.is_none() {
            let _ = self.forget();
        }
    }

    fn send(&mut self, packet: &[u8]) -> bool {
        const MESSAGE: usize = 4 + messages::SEND_SIZE;
        const CHUNK: usize = 64;

        let next = self.packets.next;
        let waiting = (next + SEND_COUNT - self.first_sending) % SEND_COUNT;
        let Some(target) = self.target.filter(|_| self.known.queue) else {
            return false;
        };
        let has_room = waiting < MAX_SENDING - 1;
        if self.problem.is_some() || !has_room || !(HEADER..=RADIO_CAPACITY).contains(&packet.len())
        {
            return false;
        }
        let header = header_length(packet[0]);
        let is_slow = packet[0] & KIND != IS_DATA || !self.known.joined;
        let mut content = messages::Content::new();
        let (code, queue) = (messages::SEND.1, PACKETS);
        content.add(&[code, 0, next as u8, queue]);
        messages::send(&mut content, packet.len(), header, target.channel, is_slow);
        debug_assert_eq!(content.as_slice().len(), MESSAGE);

        // The header and the content have to be apart, at multiples of four.
        let (header, body) = packet.split_at(header);
        let start = next % MAX_SENDING * PACKET_SIZE;
        let body_start = (MESSAGE + header.len()).next_multiple_of(4);
        self.packet_buffers.write_bytes(start, content.as_slice());
        self.packet_buffers.write_bytes(start + MESSAGE, header);
        // Nothing old may get out in between.
        let gap = [0; 3];
        let gap_start = MESSAGE + header.len();
        self.packet_buffers
            .write_bytes(start + gap_start, &gap[..body_start - gap_start]);
        self.packet_buffers.write_bytes(start + body_start, body);

        let address = self.packet_buffers.address() + start as u64;
        let parts = [
            (address, FIRST_PART),
            (address + FIRST_PART as u64, body_start - FIRST_PART),
            (address + body_start as u64, body.len()),
        ];
        let count: usize = if body.is_empty() { 2 } else { 3 };
        // How many words the packet has, and how much of the entry is in use.
        let words = packet.len().div_ceil(4);
        let chunks = (2 + 10 * count).div_ceil(CHUNK) - 1;
        self.packet_sizes
            .write(next * 2, (words | chunks << 12) as u16);
        self.packets.add(&parts[..count]);
        let filled = u32::from(PACKETS) << 16 | self.packets.next as u32;
        self.link.write(FILLED_TO_SEND, filled);
        true
    }

    fn receive(&mut self, buffer: &mut [u8; RADIO_CAPACITY]) -> Option<usize> {
        if self.problem.is_some() {
            return None;
        }
        // The card may only learn this here, because it takes some messages.
        if self.number.is_some() && !self.known.joined && self.timing.is_some() {
            let _ = self.try_to_join();
        }
        if self.kept_count > 0 {
            let place = self.first_kept;
            let length = self.kept_lengths[place];
            self.kept
                .read_bytes(place * PACKET_SIZE, &mut buffer[..length]);
            self.first_kept = (place + 1) % MAX_KEPT;
            self.kept_count -= 1;
            return Some(length);
        }
        loop {
            let Some(message) = self.received.next() else {
                self.offer_memory();
                let _ = self.check();
                return None;
            };
            let length = if message.kind == messages::RECEIVED {
                self.read_packet(&message, buffer)
            } else {
                self.handle(&message);
                None
            };
            self.offer_memory();
            if length.is_some() {
                return length;
            }
        }
    }

    fn signal(&self) -> i8 {
        self.signal
    }
}

//! What a connection does with segments that arrive.

use super::{
    CONFIRM, Connection, END, FIRST_PATIENCE, LONGEST_PATIENCE, RESET, REST, SHORTEST_PATIENCE,
    START, Segment, State, distance,
};
use crate::abi::Error;
use crate::network::buffer::CAPACITY;

impl Connection {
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
    pub(super) fn handle_answer(&mut self, segment: &Segment) {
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

    pub(super) fn open(&mut self) {
        self.state = State::Open;
        self.first = self.first.wrapping_add(1);
        (self.next, self.highest) = (self.first, self.first);
        (self.deadline, self.tries) = (None, 0);
        self.patience = FIRST_PATIENCE;
    }

    pub(super) fn handle_confirmation(&mut self, segment: &Segment, now: u64) {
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
    pub(super) fn count_repetition(&mut self) {
        self.repeated += 1;
        if self.repeated == 3 {
            let on_the_way = self.highest.wrapping_sub(self.first);
            self.limit = (on_the_way / 2).max(2 * self.packet_size);
            self.allowed = self.limit;
            self.send_first_again = true;
            self.measured = None;
        }
    }

    pub(super) fn learn_time(&mut self, time: u64) {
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
    pub(super) fn handle_data(&mut self, segment: &Segment, start: i32) {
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
    pub(super) fn add_part(&mut self, start: u32, end: u32) {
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

    pub(super) fn advance(&mut self, end: u32) {
        self.received.extend(end.wrapping_sub(self.wanted) as usize);
        self.wanted = end;
    }
}

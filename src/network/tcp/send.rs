//! What a connection sends, and when it tries again.

use super::{
    CONFIRM, Connection, END, LARGEST, LONGEST_PATIENCE, PUSH, RESET, START, Segment, State, TRIES,
    distance,
};
use crate::abi::Error;

impl Connection {
    pub(super) fn segment(&self, number: u32, flags: u8, data: &'static [u8]) -> Segment<'static> {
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

    pub(super) fn send_data(&mut self, offset: usize, size: usize, send: &mut impl FnMut(Segment)) {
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

    pub(super) fn count_sent(&mut self, count: u32, now: u64) {
        self.next = self.next.wrapping_add(count);
        if distance(self.highest, self.next) > 0 {
            self.highest = self.next;
        }
        self.deadline.get_or_insert(now + self.patience);
    }

    /// Nothing was confirmed for too long, so start again at the first byte.
    pub(super) fn give_up_waiting(&mut self) {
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
}

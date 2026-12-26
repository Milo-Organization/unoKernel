//! What the card does with messages and packets.

use super::{
    ADDRESS, Air, FAILURE_TABLE, Fault, LIST_SIZE, Parts, QUEUE_SIZE, Simulated, Told, number,
    read, write,
};
use crate::drivers::network::RADIO_CAPACITY;
use crate::drivers::network::ax200::messages::{self, Kind};
use crate::drivers::network::ax200::registers;
use crate::drivers::network::ax200::{COMMANDS, PACKETS};

impl<A: Air> Simulated<A> {
    pub fn is_idle(&self) -> bool {
        self.told == Told::default()
    }

    /// What the access point gave us, once the card knows about it.
    pub fn number(&self) -> Option<u16> {
        self.told.joined
    }

    /// Everything that the firmware has to find when it starts.
    pub(super) fn start(&mut self, information: u64) {
        assert_eq!(read::<[u16; 3]>(information)[1..], [0, 448]);
        assert_eq!(read::<u32>(information + 8), 1 << 8 | 9 << 4 | 4 << 9);
        self.lists = [24, 32, 40, 48].map(|offset| read(information + offset));
        assert_eq!(read::<u8>(information + 56), 5);
        let list_sizes = [4096, 4096, 16, 256];
        for (list, size) in self.lists.into_iter().zip(list_sizes) {
            assert!(list != 0 && list % size == 0);
        }
        // The order is that of the card, where the second processor comes first.
        let firsts = [192, 704, 1216].map(|start| read::<u64>(information + start));
        for (first, expected) in firsts.into_iter().zip(*b"ulv") {
            assert_eq!(read::<u8>(first), expected);
        }
        let second = [200, 712, 1224].map(|start| read::<u64>(information + start));
        assert!(second[0] == 0 && second[1] != 0 && second[2] == 0);
        (self.next, self.filled, self.received) = ([0; 2], [0; 2], 0);
        (self.told, self.searches) = (Told::default(), false);
        if self.fault != Fault::NoStart {
            self.is_running = true;
            self.events |= registers::IS_ALIVE;
        }
    }

    /// Gives the driver a buffer with these messages in it.
    pub(super) fn post(&mut self, messages: &[(Kind, u8, u8, &[u8])]) {
        assert!(self.is_running);
        let room = (self.offered + LIST_SIZE - self.received) % LIST_SIZE;
        assert!(room > 0, "the driver gives nothing back");
        let entry: u64 = read(self.lists[0] + self.received as u64 * 8);
        assert_eq!(entry as usize & 0xFFF, self.received);
        let mut place = entry & !0xFFF;
        let end = place + 4096;
        for ((group, code), index, queue, content) in messages {
            let group = if *group == messages::GENERAL {
                0
            } else {
                *group
            };
            write(place, content.len() as u32 + 4);
            write(place + 4, [*code, group, *index, *queue]);
            for (offset, byte) in content.iter().enumerate() {
                write(place + 8 + offset as u64, *byte);
            }
            place = (place + 8 + content.len() as u64).next_multiple_of(64);
        }
        if place < end {
            write(place, 0x5555_0000_u32);
        }
        self.received = (self.received + 1) % LIST_SIZE;
        write(self.lists[2], self.received as u16);
    }

    /// Says something that the driver did not ask for.
    pub(super) fn tell(&mut self, kind: Kind, content: &[u8]) {
        self.post(&[(kind, 0, 0x80, content)]);
    }

    pub(super) fn say_alive(&mut self) {
        let mut content = [0; 128];
        content[..2].copy_from_slice(&0xCAFE_u16.to_le_bytes());
        content[20..24].copy_from_slice(&FAILURE_TABLE.to_le_bytes());
        self.tell(messages::ALIVE, &content);
    }

    /// Lets the driver have what is in the air.
    pub(super) fn listen(&mut self) {
        let mut packet = [0; RADIO_CAPACITY];
        while let Some((length, channel)) = self.air.take(&mut packet) {
            // A search gets to every channel.
            if self.searches || self.told.channel == Some(channel) {
                self.receive(&packet[..length]);
            }
        }
        if self.searches {
            self.searches = false;
            self.tell(messages::SEARCH_DONE, &[0; 16]);
        }
    }

    pub(super) fn receive(&mut self, packet: &[u8]) {
        const DESCRIPTION: usize = 48;
        const HAS_PADDING: u8 = 1 << 5;

        let has_priority = packet[0] == 0x88;
        let header = if has_priority { 26 } else { 24 };
        let padding = if has_priority { 2 } else { 0 };
        let is_encrypted = packet[1] & 0x40 != 0;
        // This leaves the first bytes of encrypted packets in front.
        let front = header + if is_encrypted { 8 } else { 0 };
        let mut content = [0; DESCRIPTION + RADIO_CAPACITY + 8];
        let length = packet.len() + padding;
        content[..2].copy_from_slice(&(length as u16).to_le_bytes());
        content[3] = if has_priority { HAS_PADDING } else { 0 };
        let state = 0b11 | if is_encrypted { 0b010 << 8 } else { 0 };
        content[12..16].copy_from_slice(&u32::to_le_bytes(state));
        content[32..34].copy_from_slice(&[52, 0]);
        content[36..40].copy_from_slice(&1000_u32.to_le_bytes());
        let (start, rest) = packet.split_at(front.min(packet.len()));
        content[DESCRIPTION..][..start.len()].copy_from_slice(start);
        content[DESCRIPTION + start.len() + padding..][..rest.len()].copy_from_slice(rest);
        // One that is damaged comes in the same buffer.
        let mut damaged = [0; DESCRIPTION + 40];
        damaged[..2].copy_from_slice(&[40, 0]);
        self.post(&[
            (messages::RECEIVED, 0, 0x80, &damaged),
            (
                messages::RECEIVED,
                0,
                0x80,
                &content[..DESCRIPTION + length],
            ),
        ]);
    }

    pub(super) fn handle_commands(&mut self) {
        while self.next[0] != self.filled[0] {
            let index = self.next[0];
            self.next[0] = (index + 1) % QUEUE_SIZE;
            let parts = Parts::read(self.lists[3], index);
            let message = parts.as_slice();
            let kind = (message[1], message[0]);
            assert_eq!(message[2..4], [index as u8, COMMANDS]);
            let content = &message[8..];
            assert_eq!(number(message, 4) as usize & 0xFFFF, content.len());
            let version = if kind == messages::SET_RECEIVERS {
                2
            } else {
                0
            };
            assert_eq!(message[7], version);
            let size = messages::SIZES.iter().find(|(known, _)| *known == kind);
            assert_eq!(
                size.map(|(_, size)| *size),
                Some(content.len()),
                "{kind:x?}"
            );
            match self.fault {
                Fault::Ignore(ignored) if ignored == kind => continue,
                Fault::Crash => {
                    self.events |= registers::FIRMWARE_FAILED;
                    return;
                }
                _ => {}
            }
            let mut answer = [0; 480];
            let length = self.handle(kind, content, &mut answer);
            let is_refused = self.fault == Fault::Refuse(kind);
            let answered = (kind.0 | if is_refused { 0x40 } else { 0 }, kind.1);
            self.post(&[(answered, index as u8, COMMANDS, &answer[..length])]);
            self.go_on_after(kind);
            if self.searches {
                self.air.search();
            }
        }
    }

    /// Checks a message, and returns how long the answer is.
    pub(super) fn handle(&mut self, kind: Kind, content: &[u8], answer: &mut [u8; 480]) -> usize {
        const ADD: u32 = 1;
        const REMOVE: u32 = 3;

        let action = if content.len() >= 8 {
            number(content, 4)
        } else {
            0
        };
        let mut put = |offset: usize, value: u32| {
            answer[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        };
        let told = &mut self.told;
        match kind {
            messages::GET_PROPERTIES => {
                put(8, 0b11);
                put(20, 1);
                put(24, 110);
                // Channels 1 to 11 and 36.
                [0..11, 14..15]
                    .into_iter()
                    .flatten()
                    .for_each(|place| put(28 + place * 4, 0b1001));
                28 + 110 * 4
            }
            messages::SET_COUNTRY => {
                put(16, 110);
                [0..13, 14..16]
                    .into_iter()
                    .flatten()
                    .for_each(|place| put(20 + place * 4, 0b1001));
                20 + 110 * 4
            }
            messages::SEARCH => {
                assert!(!self.searches);
                let count = usize::from(content[45]);
                assert_eq!(count, 15);
                for (place, channel) in (1..=13).chain([36, 40]).enumerate() {
                    let entry = &content[48 + place * 8..][..8];
                    let band = u8::from(channel <= 14);
                    assert_eq!(entry, [0, 0, 0, 0, channel, band, 1, 0]);
                }
                // The question starts right after where its parts are.
                let question = &content[48 + 67 * 8 + 12 + 20..];
                assert_eq!(question[..2], [0x40, 0]);
                assert_eq!(question[10..16], ADDRESS);
                assert_eq!(question[26..28], [1, 8]);
                self.searches = true;
                0
            }
            messages::END_SEARCH => {
                self.searches = false;
                0
            }
            messages::CHANGE_CHANNEL if action == ADD => {
                assert_eq!(told.channel, None);
                let channel = number(content, 8) as u8;
                assert_eq!(content[12..16], [u8::from(channel <= 14), 0, 0, 0]);
                told.channel = Some(channel);
                0
            }
            messages::CHANGE_CHANNEL => {
                assert!(action == REMOVE && !told.mac && told.channel.take().is_some());
                0
            }
            messages::CHANGE_MAC => {
                match action {
                    ADD => assert!(told.channel.is_some() && !told.mac),
                    REMOVE => assert!(told.mac && !told.binding && told.joined.is_none()),
                    _ => assert!(told.queue.is_some()),
                }
                told.mac = action != REMOVE;
                if told.mac {
                    assert_eq!(content[16..22], ADDRESS);
                    assert_eq!(number(content, 100 + 16), 100);
                    // Queue 2 is the one for normal packets, and 4 for voice.
                    assert_eq!(content[60..68], [0; 8]);
                    assert_eq!(content[76..84], [15, 0, 0xFF, 3, 3, 1 << 2, 0, 0]);
                    assert_eq!(content[92..97], [3, 0, 7, 0, 2]);
                    assert_eq!(content[97], 1 << 4);
                    let is_joined = number(content, 100) == 1;
                    told.joined = is_joined.then(|| number(content, 100 + 36) as u16);
                    // The beacon came at 1000, and says that all wake up after
                    // the next one.
                    let expected = if is_joined { 1000 + 100 * 1024 } else { 0 };
                    assert_eq!(number(content, 104), expected);
                    let period = if is_joined { 300 } else { 100 };
                    assert_eq!(number(content, 100 + 24), period);
                } else {
                    assert!(content[8..].iter().all(|&byte| byte == 0));
                }
                0
            }
            messages::CHANGE_BINDING => {
                assert!(told.mac && told.binding == (action == REMOVE) && !told.station);
                told.binding = action == ADD;
                4
            }
            messages::CHANGE_STATION => {
                let is_new = content[0] == 0;
                assert!(told.binding && told.station != is_new);
                assert_eq!(content[8..14] != [0; 6], is_new);
                told.station = true;
                put(0, 1);
                4
            }
            messages::REMOVE_STATION => {
                assert!(told.station && told.queue.is_none());
                told.station = false;
                4
            }
            messages::CHANGE_QUEUE => {
                assert!(told.station);
                // This one has zero for adding, and one for removing.
                if number(content, 0) == 0 {
                    assert_eq!(told.queue, None);
                    let address = |offset| {
                        let high = number(content, offset + 4);
                        u64::from(high) << 32 | u64::from(number(content, offset))
                    };
                    told.queue = Some((address(20), address(28)));
                    (self.next[1], self.filled[1]) = (0, 0);
                    put(0, u32::from(PACKETS));
                } else {
                    assert!(told.queue.take().is_some());
                }
                8
            }
            messages::SET_RATES => {
                assert!(told.joined.is_some());
                0
            }
            _ => 4,
        }
    }

    /// Some messages have more consequences, which come after the answer.
    pub(super) fn go_on_after(&mut self, kind: Kind) {
        match kind {
            messages::END_START => self.tell(messages::READY, &[]),
            messages::PROTECT => {
                self.tell(messages::PROTECTION_CHANGED, &[0; 16]);
            }
            messages::END_SEARCH => self.tell(messages::SEARCH_DONE, &[0; 16]),
            _ => {}
        }
    }

    pub(super) fn handle_packets(&mut self) {
        while self.next[1] != self.filled[1] {
            let index = self.next[1];
            self.next[1] = (index + 1) % QUEUE_SIZE;
            let (sizes, list) = self.told.queue.expect("there is a queue");
            let parts = Parts::read(list, index);
            let message = parts.as_slice();
            assert_eq!(message[..4], [messages::SEND.1, 0, index as u8, PACKETS]);
            let length = number(message, 4) as usize & 0xFFFF;
            let assist = number(message, 4) >> 16;
            let (header, padding) = if message[24] == 0x88 {
                (26, 2)
            } else {
                (24, 0)
            };
            assert_eq!(assist, ((header / 2) << 8) | u32::from(padding > 0) << 13);
            let mut packet = [0; RADIO_CAPACITY];
            let (start, rest) = message[24..].split_at(header as usize);
            packet[..start.len()].copy_from_slice(start);
            packet[start.len()..length].copy_from_slice(&rest[padding..]);
            assert_eq!(start.len() + rest.len(), length + padding);
            let packet = &packet[..length];
            let words: u16 = read(sizes + index as u64 * 2);
            assert_eq!(usize::from(words) & 0xFFF, length.div_ceil(4));
            assert_eq!(usize::from(words) >> 12, (2 + parts.count * 10 - 1) / 64);
            // Only packets with data may go at any speed, and only after the card
            // knows which ones there are.
            let is_fixed = number(message, 8) & 1 != 0;
            let is_data = packet[0] & 0x7F == 0x08;
            assert_eq!(is_fixed, !is_data || self.told.joined.is_none());
            assert_eq!(number(message, 8) & 2, 2);
            assert_eq!(number(message, 20) != 0, is_fixed);

            let channel = self.told.channel.expect("there is a channel");
            self.air.handle(packet, channel);
            let mut answer = [0; 48];
            answer[0] = 1;
            answer[40] = 1;
            answer[44..].copy_from_slice(&(self.next[1] as u32).to_le_bytes());
            self.post(&[(messages::SEND, index as u8, PACKETS, &answer)]);
        }
        if self.told.queue.is_some() {
            self.listen();
        }
    }
}

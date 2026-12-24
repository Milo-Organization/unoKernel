//! A simulated card, because no virtual machine has one. It checks that the
//! driver does everything in the right order, and that all messages have the
//! right size. What it cannot show is whether a real card agrees.

use super::firmware::{self, Firmware};
use super::messages::{self, Kind};
use super::registers::{self, Bus};
use super::{COMMANDS, Card, PACKETS};
use crate::drivers::network::{HardwareAddress, RADIO_CAPACITY, Radio, Target};
use crate::drivers::pci::SharedMemory;
use core::ptr;

/// Whoever is within reach of the card.
pub trait Air {
    /// The card starts to listen on every channel for a bit.
    fn search(&mut self) {}
    /// Gets a packet that was sent on this channel.
    fn handle(&mut self, packet: &[u8], channel: u8);
    /// Returns the length of the next packet, and which channel it is on.
    fn take(&mut self, buffer: &mut [u8; RADIO_CAPACITY]) -> Option<(usize, u8)>;
}

/// What goes wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    None,
    /// Every register reads as if there was no card.
    Gone,
    TurnedOff,
    /// The firmware never starts.
    NoStart,
    /// It crashes at the next message.
    Crash,
    /// It ignores this kind of message.
    Ignore(Kind),
    Refuse(Kind),
}

const ADDRESS: HardwareAddress = [2, 0, 0, 0, 0, 2];
const LIST_SIZE: usize = 512;
const QUEUE_SIZE: usize = 256;
const FAILURE_TABLE: u32 = 0x40_1000;

/// What the card knows. Every part needs the ones before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Told {
    channel: Option<u8>,
    mac: bool,
    binding: bool,
    station: bool,
    queue: Option<(u64, u64)>,
    joined: Option<u16>,
}

pub struct Simulated<A> {
    pub air: A,
    pub fault: Fault,
    registers: [u32; 0x600 / 4],
    inner_address: u32,
    memory_address: u32,
    is_running: bool,
    events: u32,
    /// Where the lists are: free, used, state, and the one with messages.
    lists: [u64; 4],
    /// How much of each list the card has handled.
    next: [usize; 2],
    filled: [usize; 2],
    received: usize,
    /// How far the driver lets it use the list.
    offered: usize,
    told: Told,
    searches: bool,
}

/// Reads what the driver has in its memory.
fn read<T: Copy>(address: u64) -> T {
    // SAFETY: the driver gave the card this address, and keeps the memory. The
    // kernel can reach all of it at the same address.
    unsafe { ptr::read_unaligned(address as *const T) }
}

fn write<T: Copy>(address: u64, value: T) {
    // SAFETY: the same.
    unsafe { ptr::write_unaligned(address as *mut T, value) };
}

/// A copy of something that is in several parts.
struct Parts {
    bytes: [u8; 2304],
    length: usize,
    count: usize,
}

impl Parts {
    /// Reads an entry of a list with things to send.
    fn read(list: u64, number: usize) -> Self {
        let entry = list + (number * 256) as u64;
        let count = usize::from(read::<u16>(entry));
        assert!((1..=25).contains(&count));
        let mut parts = Self {
            bytes: [0; 2304],
            length: 0,
            count,
        };
        for part in 0..count as u64 {
            let place = entry + 2 + part * 10;
            let (length, address): (u16, u64) = (read(place), read(place + 2));
            assert!(length > 0 && address != 0);
            // Real cards need this for the first part.
            assert!(part > 0 || length <= 20);
            for offset in 0..u64::from(length) {
                parts.bytes[parts.length] = read(address + offset);
                parts.length += 1;
            }
        }
        parts
    }

    fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

fn number(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

impl<A: Air> Simulated<A> {
    pub fn new(air: A) -> Self {
        Self {
            air,
            fault: Fault::None,
            registers: [0; 0x600 / 4],
            inner_address: 0,
            memory_address: 0,
            is_running: false,
            events: 0,
            lists: [0; 4],
            next: [0; 2],
            filled: [0; 2],
            received: 0,
            offered: 0,
            told: Told::default(),
            searches: false,
        }
    }

    pub fn is_idle(&self) -> bool {
        self.told == Told::default()
    }

    /// What the access point gave us, once the card knows about it.
    pub fn number(&self) -> Option<u16> {
        self.told.joined
    }

    /// Everything that the firmware has to find when it starts.
    fn start(&mut self, information: u64) {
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
    fn post(&mut self, messages: &[(Kind, u8, u8, &[u8])]) {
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
    fn tell(&mut self, kind: Kind, content: &[u8]) {
        self.post(&[(kind, 0, 0x80, content)]);
    }

    fn say_alive(&mut self) {
        let mut content = [0; 128];
        content[..2].copy_from_slice(&0xCAFE_u16.to_le_bytes());
        content[20..24].copy_from_slice(&FAILURE_TABLE.to_le_bytes());
        self.tell(messages::ALIVE, &content);
    }

    /// Lets the driver have what is in the air.
    fn listen(&mut self) {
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

    fn receive(&mut self, packet: &[u8]) {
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

    fn handle_commands(&mut self) {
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
    fn handle(&mut self, kind: Kind, content: &[u8], answer: &mut [u8; 480]) -> usize {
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
    fn go_on_after(&mut self, kind: Kind) {
        match kind {
            messages::END_START => self.tell(messages::READY, &[]),
            messages::PROTECT => {
                self.tell(messages::PROTECTION_CHANGED, &[0; 16]);
            }
            messages::END_SEARCH => self.tell(messages::SEARCH_DONE, &[0; 16]),
            _ => {}
        }
    }

    fn handle_packets(&mut self) {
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

impl<A: Air> Bus for &'static mut Simulated<A> {
    fn read(&mut self, offset: u64) -> u32 {
        const INNER_DATA: u64 = 0x450;
        const MEMORY_DATA: u64 = 0x41C;
        const RECEIVE_STATE: u32 = 0x309_9808 & 0xF_FFFF;

        let value = self.registers[offset as usize / 4];
        if self.fault == Fault::Gone {
            return u32::MAX;
        }
        match offset {
            registers::EVENTS => {
                if self.is_running && self.fault == Fault::None {
                    self.listen();
                }
                self.events
            }
            registers::CONTROL => {
                let has_clock = value >> 2 & 1;
                let is_allowed = self.fault != Fault::TurnedOff;
                value & 0xFF | has_clock | u32::from(is_allowed) << 27
            }
            0x388 => 0,
            0x38C => 0,
            // The address, in the order that the card has it.
            0x380 => u32::from_be_bytes([2, 0, 0, 0]),
            0x384 => u32::from_be_bytes([0, 0, 0, 2]),
            // Transfers stop at once.
            0x020 => value | 1 << 8,
            INNER_DATA if self.inner_address == RECEIVE_STATE => 1 << 31,
            INNER_DATA => 0,
            MEMORY_DATA => {
                let place = (self.memory_address - FAILURE_TABLE) / 4;
                self.memory_address += 4;
                place + 1
            }
            _ => value,
        }
    }

    unsafe fn write(&mut self, offset: u64, value: u32) {
        const RESET: u64 = 0x020;
        const INNER_READ_ADDRESS: u64 = 0x448;
        const INNER_WRITE_ADDRESS: u64 = 0x444;
        const INNER_WRITE_DATA: u64 = 0x44C;
        const MEMORY_ADDRESS: u64 = 0x40C;

        if self.fault == Fault::Gone {
            return;
        }
        match offset {
            registers::EVENTS => self.events &= !value,
            RESET if value & 1 << 7 != 0 => {
                (self.is_running, self.events) = (false, 0);
            }
            INNER_READ_ADDRESS | INNER_WRITE_ADDRESS => {
                assert_eq!(value >> 24, 3);
                self.inner_address = value & 0xF_FFFF;
            }
            INNER_WRITE_DATA if self.inner_address == registers::INNER_START & 0xF_FFFF => {
                assert!(!self.is_running && value == 1);
                let place = registers::START_INFORMATION as usize / 4;
                let [low, high] = [place, place + 1].map(|p| u64::from(self.registers[p]));
                self.start(high << 32 | low);
            }
            MEMORY_ADDRESS => self.memory_address = value,
            registers::FILLED_FREE => {
                assert_eq!(value % 8, 0);
                self.offered = value as usize;
                if value == 8 && self.received == 0 {
                    self.say_alive();
                }
            }
            registers::FILLED_TO_SEND => {
                let (queue, filled) = (value >> 16, value as usize & 0xFFFF);
                self.filled[queue as usize] = filled;
                if self.is_running {
                    self.handle_commands();
                    self.handle_packets();
                }
            }
            _ if (offset as usize) < 0x600 => self.registers[offset as usize / 4] = value,
            _ => panic!("there is no register {offset:#x}"),
        }
    }
}

/// Puts something in memory that nothing else uses, because the stack is small.
#[inline(never)]
fn keep<T>(value: T) -> &'static mut T {
    let memory = SharedMemory::new_block(size_of::<T>()).expect("there is memory");
    let place = memory.address() as *mut T;
    // SAFETY: the memory is big enough, starts a page, and nobody else has it.
    // It never gets freed.
    unsafe {
        place.write(value);
        &mut *place
    }
}

/// Turns on a card that is not real.
#[inline(never)]
pub fn new_card<A: Air>(air: A) -> Card<&'static mut Simulated<A>> {
    let mut file = [0; 512];
    let length = firmware::example(&mut file);
    let bus = keep(Simulated::new(air));
    let mut card = Card::new(bus, true, &file[..length]).expect("it is fine");
    assert_eq!(card.start(), Ok(()));
    card
}

/// Sends back what it gets.
struct Echo(Option<([u8; RADIO_CAPACITY], usize, u8)>);

impl Air for Echo {
    fn handle(&mut self, packet: &[u8], channel: u8) {
        let mut copy = [0; RADIO_CAPACITY];
        copy[..packet.len()].copy_from_slice(packet);
        self.0 = Some((copy, packet.len(), channel));
    }

    fn take(&mut self, buffer: &mut [u8; RADIO_CAPACITY]) -> Option<(usize, u8)> {
        let (packet, length, channel) = self.0.take()?;
        *buffer = packet;
        Some((length, channel))
    }
}

/// The rest of the tests are in `crate::network::wifi`. This is about what goes
/// wrong.
pub fn self_test(real_file: Option<&[u8]>) {
    firmware::self_test();
    if let Some(file) = real_file {
        let firmware = Firmware::parse(file).expect("it is fine");
        let mut counts = [0; 3];
        firmware.sections().for_each(|(part, _)| counts[part] += 1);
        assert_eq!((counts, firmware.radio), ([14, 15, 19], 0x0033_0018));
        crate::println!("wi-fi: the real firmware file is fine, {}", firmware.name());
    }

    let mut buffer = [0; RADIO_CAPACITY];
    let mut card = new_card(Echo(None));
    assert_eq!((card.address(), card.problem()), (ADDRESS, None));
    // More messages than there is room for.
    for _ in 0..LIST_SIZE + 10 {
        card.search();
        assert!(card.is_searching());
        assert_eq!(card.receive(&mut buffer), None);
        assert_eq!(card.receive(&mut buffer), None);
        assert!(!card.is_searching());
    }
    let target = Target {
        address: [2, 0, 0, 0, 0, 1],
        channel: 40,
        interval: 100,
    };
    // Nothing gets sent without somewhere to send it.
    assert!(!card.send(&[8; 30]));
    card.search();
    assert!(card.prepare(target) && !card.is_searching());
    // All lengths and kinds, and more packets than there is room for.
    for length in (34..=RADIO_CAPACITY).step_by(3) {
        for (kind, flags) in [(0x08, 0), (0x88, 0), (0x08, 0x40), (0x88, 0x40), (0xB0, 0)] {
            let mut packet: [u8; RADIO_CAPACITY] = core::array::from_fn(|place| place as u8);
            packet[..2].copy_from_slice(&[kind, flags]);
            assert!(card.send(&packet[..length]));
            assert_eq!(card.receive(&mut buffer), Some(length));
            assert_eq!(buffer[..length], packet[..length]);
            assert_eq!(card.signal(), -52);
        }
    }
    assert!(!card.send(&buffer[..23]));
    assert!(card.prepare(target));
    card.leave();
    assert!(card.link.bus().is_idle());

    for (fault, problem) in [
        (Fault::Gone, "the card is gone"),
        (Fault::Crash, "its firmware crashed"),
        (
            Fault::TurnedOff,
            "a switch or key of this device turned Wi-Fi off",
        ),
        (Fault::Ignore(messages::SEARCH), "it does not answer"),
        (
            Fault::Refuse(messages::SEARCH),
            "it refuses to do something",
        ),
    ] {
        card.link.bus().fault = fault;
        card.search();
        card.receive(&mut buffer);
        assert_eq!(card.problem(), Some(problem));
        assert!(!card.is_searching() && !card.prepare(target));
        assert!(!card.send(&[8; 30]) && card.receive(&mut buffer).is_none());
        card.link.bus().fault = Fault::None;
        // It has to start again to work again.
        card.search();
        assert_eq!(card.problem(), Some(problem));
        assert_eq!(card.start(), Ok(()));
        card.search();
        assert!(card.is_searching());
        card.receive(&mut buffer);
        card.receive(&mut buffer);
        assert!(!card.is_searching());
    }
    for fault in [Fault::Gone, Fault::TurnedOff, Fault::NoStart] {
        card.link.bus().fault = fault;
        assert!(card.start().is_err() && card.problem().is_some());
    }
    card.link.bus().fault = Fault::None;
    assert_eq!(card.start(), Ok(()));
}

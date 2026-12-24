//! Realtek's network cards, which most boards without one from Intel have.
//!
//! The newest models still work much like the 8139C+ from 2001. They mostly
//! differ in where a few registers are, and in what has to be turned on.

use super::{Driver, FRAME_CAPACITY, HardwareAddress, new_pages};
use crate::drivers::pci::{Device, Registers, SharedPage};
use crate::process::task;
use crate::util::text::Text;
use core::fmt::Write;
use core::sync::atomic::{Ordering, fence};

const REALTEK: u16 = 0x10EC;

/// The generations, from oldest to newest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// 100 megabits, and the only one that virtual machines know.
    Old,
    /// 1 gigabit, before and after some registers moved.
    Gigabit,
    LateGigabit,
    /// 2.5 gigabits.
    Fast,
}

// Registers that are the same everywhere.
const GROUPS: u64 = 0x08;
const SEND_LIST: u64 = 0x20;
const COMMAND: u64 = 0x37;
const SEND_SETTINGS: u64 = 0x40;
const RECEIVE_SETTINGS: u64 = 0x44;
const LOCK: u64 = 0x50;
const LARGEST_PACKET: u64 = 0xDA;
const LIST_SETTINGS: u64 = 0xE0;
const RECEIVE_LIST: u64 = 0xE4;

// Commands.
const RESET: u8 = 1 << 4;
const RECEIVE: u8 = 1 << 3;
const SEND: u8 = 1 << 2;

const COUNT: usize = 32;
/// The size of an entry in a list.
const ENTRY: usize = 16;

// Flags of an entry.
const IS_CARDS: u32 = 1 << 31;
const IS_LAST_ENTRY: u32 = 1 << 30;
const IS_WHOLE: u32 = 0b11 << 28;

const BUFFER_SIZE: u32 = 2048;
/// Shorter packets are not allowed, and not all models make them longer.
const SHORTEST: usize = 60;

pub fn is_supported(device: &Device) -> bool {
    kind_of(device).is_some()
}

fn kind_of(device: &Device) -> Option<Kind> {
    match device.model() {
        // Before that, they had no lists.
        (REALTEK, 0x8139) if device.revision() >= 0x20 => Some(Kind::Old),
        (REALTEK, 0x2502 | 0x2600 | 0x8136 | 0x8161 | 0x8162 | 0x8167..=0x8169) => {
            Some(Kind::Gigabit)
        }
        (REALTEK, 0x3000 | 0x8125) => Some(Kind::Fast),
        _ => None,
    }
}

pub struct Card {
    registers: Registers,
    kind: Kind,
    model: u16,
    address: HardwareAddress,
    received: [SharedPage; COUNT],
    receive_list: SharedPage,
    next_received: usize,
    to_send: [SharedPage; COUNT],
    send_list: SharedPage,
    next_to_send: usize,
}

fn end_flag(place: usize) -> u32 {
    if place == COUNT - 1 { IS_LAST_ENTRY } else { 0 }
}

impl Card {
    /// # Safety
    /// No other driver may use this device.
    pub unsafe fn open(device: &Device) -> Result<Self, &'static str> {
        const UNLOCKED: u8 = 0xC0;
        /// The largest transfers over the bus, and the usual distance between
        /// packets.
        const LARGE_TRANSFERS: u32 = 7 << 8;
        const GAP: u32 = 3 << 24;
        const NO_THRESHOLD: u32 = 7 << 13;
        const FOR_US: u32 = 1 << 1;
        const FOR_EVERYONE: u32 = 1 << 3;

        let mut kind = kind_of(device).ok_or("this is not a Realtek card")?;
        // The first range is for ports. Later models have two ranges of memory.
        let range = if kind == Kind::Old || device.model().1 == 0x8169 || device.model().1 == 0x8167
        {
            1
        } else {
            2
        };
        // SAFETY: the caller promises that the device is ours. The lists are
        // complete before the card gets to know them.
        unsafe {
            let registers = device.open(range)?;
            let address: HardwareAddress =
                core::array::from_fn(|i| registers.read_part::<u8>(i as u64));
            if matches!(address, [0, 0, 0, 0, 0, 0] | [0xFF, ..]) {
                return Err("the network card has no address");
            }
            registers.write_part::<u8>(COMMAND, RESET);
            if !task::poll_for(500, || registers.read_part::<u8>(COMMAND) & RESET == 0) {
                return Err("the network card does not start again");
            }
            let version = registers.read(SEND_SETTINGS) >> 20 & 0x7C0;
            if kind == Kind::Gigabit && version >= 0x4C0 {
                kind = Kind::LateGigabit;
            }

            let long_addresses = kind != Kind::Old;
            let card = Self {
                registers,
                kind,
                model: device.model().1,
                address,
                received: new_pages(long_addresses)?,
                receive_list: SharedPage::new(long_addresses)?,
                next_received: 0,
                to_send: new_pages(long_addresses)?,
                send_list: SharedPage::new(long_addresses)?,
                next_to_send: 0,
            };
            for (i, page) in card.received.iter().enumerate() {
                card.receive_list.write(i * ENTRY + 8, page.address());
                card.offer(i);
            }
            for (i, page) in card.to_send.iter().enumerate() {
                card.send_list.write(i * ENTRY + 8, page.address());
                card.send_list.write(i * ENTRY, end_flag(i));
            }

            let registers = &card.registers;
            registers.write_part::<u8>(LOCK, UNLOCKED);
            card.silence();
            card.prepare();
            // Bits for the lists of the first model, which are always on later.
            let settings: u16 = if kind == Kind::Old { 0b1011 } else { 1 << 3 };
            registers.write_part::<u16>(LIST_SETTINGS, settings);
            registers.write_part::<u16>(LARGEST_PACKET, BUFFER_SIZE as u16);
            if kind == Kind::Old {
                // It only accepts the rest once it is on.
                registers.write_part::<u8>(COMMAND, SEND | RECEIVE);
            }
            // The upper half has to come first.
            for (offset, list) in [
                (SEND_LIST, &card.send_list),
                (RECEIVE_LIST, &card.receive_list),
            ] {
                registers.write(offset + 4, (list.address() >> 32) as u32);
                registers.write(offset, list.address() as u32);
            }
            registers.write_part::<u8>(COMMAND, SEND | RECEIVE);
            registers.write(SEND_SETTINGS, GAP | LARGE_TRANSFERS);
            let threshold = match kind {
                Kind::Old | Kind::Gigabit => NO_THRESHOLD,
                Kind::LateGigabit => 0b11 << 14,
                Kind::Fast => 1 << 30,
            };
            // No groups, except for everyone.
            registers.write_long(GROUPS, 0);
            registers.write(
                RECEIVE_SETTINGS,
                threshold | LARGE_TRANSFERS | FOR_US | FOR_EVERYONE,
            );
            registers.write_part::<u8>(LOCK, 0);
            card.start_cable();
            Ok(card)
        }
    }

    /// The driver asks for packets by itself, so the card must not interrupt.
    ///
    /// # Safety
    /// The card must be ours.
    unsafe fn silence(&self) {
        unsafe {
            if self.kind == Kind::Fast {
                self.registers.write(0x38, 0);
                self.registers.write(0x3C, u32::MAX);
            } else {
                self.registers.write_part::<u16>(0x3C, 0);
                self.registers.write_part::<u16>(0x3E, u16::MAX);
            }
        }
    }

    /// Turns on what newer models keep off after a reset.
    ///
    /// # Safety
    /// The card must be ours, and not running.
    unsafe fn prepare(&self) {
        const EXTRAS: u64 = 0xF0;
        const BLOCKS_PACKETS: u32 = 1 << 19;
        let registers = &self.registers;
        unsafe {
            if self.kind == Kind::Fast {
                registers.write_part::<u16>(0x382, 0x221B);
                // Only one list, and entries in the old format.
                registers.write(0x4500, 0);
                registers.write_part::<u16>(0x4800, 0);
                self.change_inside(0xEB58, 0x0001, 0);
                self.change_inside(0xE614, 0x0700, 0x0400);
                self.change_inside(0xE63E, 0x0C30, 0);
                self.change_inside(0xC0B4, 0, 0x000C);
            }
            if self.kind >= Kind::LateGigabit {
                registers.write(EXTRAS, registers.read(EXTRAS) & !BLOCKS_PACKETS);
            }
        }
    }

    /// Changes a register that is behind another one.
    ///
    /// # Safety
    /// The card must have this register.
    unsafe fn change_inside(&self, register: u32, clear: u16, set: u16) {
        const INSIDE: u64 = 0xB0;
        unsafe {
            self.registers.write(INSIDE, register << 15);
            let value = self.registers.read(INSIDE) as u16 & !clear | set;
            let command = IS_CARDS | register << 15 | u32::from(value);
            self.registers.write(INSIDE, command);
        }
    }

    /// Wakes the part up that talks over the cable, and lets it agree on a speed
    /// with the other end.
    ///
    /// # Safety
    /// The card must be ours.
    unsafe fn start_cable(&self) {
        const POWER: u64 = 0x6F;
        const NEGOTIATE_AGAIN: u32 = 0x1200;
        let registers = &self.registers;
        let (offset, register) = match self.kind {
            // This one does it by itself.
            Kind::Old => return,
            Kind::Gigabit => (0x60, 0),
            Kind::LateGigabit | Kind::Fast => (0xB8, 0xA400 << 15),
        };
        unsafe {
            registers.write_part::<u8>(POWER, registers.read_part::<u8>(POWER) | 0xC0);
            registers.write(offset, IS_CARDS | register | NEGOTIATE_AGAIN);
        }
        task::poll_for(20, || registers.read(offset) & IS_CARDS == 0);
    }

    /// Lets the card put a packet in a place.
    fn offer(&self, place: usize) {
        self.receive_list.write(place * ENTRY + 4, 0u32);
        fence(Ordering::SeqCst);
        let state = IS_CARDS | end_flag(place) | BUFFER_SIZE;
        self.receive_list.write(place * ENTRY, state);
    }
}

impl Driver for Card {
    fn name(&self) -> Text {
        let mut text = Text::EMPTY;
        let _ = write!(text, "Realtek {:04x}", self.model);
        text
    }

    fn address(&self) -> HardwareAddress {
        self.address
    }

    fn is_connected(&self) -> bool {
        if self.kind == Kind::Old {
            // The bit says that there is no connection.
            self.registers.read_part::<u8>(0x58) & 1 << 2 == 0
        } else {
            let state = self.registers.read_part::<u8>(0x6C);
            state != u8::MAX && state & 1 << 1 != 0
        }
    }

    fn send(&mut self, packet: &[u8]) -> bool {
        let place = self.next_to_send;
        let state: u32 = self.send_list.read(place * ENTRY);
        if state & IS_CARDS != 0 || packet.len() > FRAME_CAPACITY {
            return false;
        }
        let page = &self.to_send[place];
        if packet.len() < SHORTEST {
            page.write(0, [0u8; SHORTEST]);
        }
        page.copy_from(packet);
        self.send_list.write(place * ENTRY + 4, 0u32);
        fence(Ordering::SeqCst);
        let length = packet.len().max(SHORTEST) as u32;
        let state = IS_CARDS | IS_WHOLE | end_flag(place) | length;
        self.send_list.write(place * ENTRY, state);
        fence(Ordering::SeqCst);
        self.next_to_send = (place + 1) % COUNT;
        // SAFETY: the entry is complete.
        unsafe {
            match self.kind {
                Kind::Old => self.registers.write_part::<u8>(0xD9, 1 << 6),
                Kind::Gigabit | Kind::LateGigabit => self.registers.write_part::<u8>(0x38, 1 << 6),
                Kind::Fast => self.registers.write_part::<u16>(0x90, 1),
            }
        }
        true
    }

    fn receive(&mut self, buffer: &mut [u8; FRAME_CAPACITY]) -> Option<usize> {
        const CHECKSUM: usize = 4;
        let error = if self.kind == Kind::Old {
            1 << 20
        } else {
            1 << 21
        };

        // Damaged packets, and ones that are too long, get left out.
        for _ in 0..COUNT {
            let place = self.next_received;
            let state: u32 = self.receive_list.read(place * ENTRY);
            if state & IS_CARDS != 0 {
                return None;
            }
            fence(Ordering::SeqCst);
            let length = ((state & 0x1FFF) as usize).checked_sub(CHECKSUM);
            let length = length
                .filter(|&length| length <= FRAME_CAPACITY)
                .filter(|_| state & (IS_WHOLE | error) == IS_WHOLE);
            if let Some(length) = length {
                self.received[place].copy_to(&mut buffer[..length]);
            }
            self.offer(place);
            self.next_received = (place + 1) % COUNT;
            if length.is_some() {
                return length;
            }
        }
        None
    }
}

//! Intel's gigabit network cards. They have worked the same way since 2000, and
//! many boards have one built in.
//!
//! There is no standard for built-in network cards, so drivers have to know the
//! numbers of all models that they work with.

use super::{Driver, FRAME_CAPACITY, HardwareAddress};
use crate::drivers::pci::{Device, Registers, SharedPage};
use crate::process::task;
use crate::util::text::Text;
use core::fmt::Write;
use core::ops::RangeInclusive;
use core::sync::atomic::{Ordering, fence};

const INTEL: u16 = 0x8086;

/// Models of the families that Intel calls e1000 and e1000e.
const MODELS: [RangeInclusive<u16>; 46] = [
    0x0D4C..=0x0D4F,
    0x0D53..=0x0D55,
    0x0DC5..=0x0DC8,
    0x1000..=0x1001,
    0x1004..=0x1004,
    0x1008..=0x1009,
    0x100C..=0x101A,
    0x101D..=0x101E,
    0x1026..=0x1028,
    0x1049..=0x104D,
    0x105E..=0x1060,
    0x1075..=0x107F,
    0x108A..=0x108C,
    0x1096..=0x1096,
    0x1098..=0x109A,
    0x10A4..=0x10A5,
    0x10B5..=0x10B5,
    0x10B9..=0x10C0,
    0x10C2..=0x10C5,
    0x10CB..=0x10CE,
    0x10D3..=0x10D5,
    0x10D9..=0x10DA,
    0x10DE..=0x10DF,
    0x10E5..=0x10E5,
    0x10EA..=0x10EB,
    0x10EF..=0x10F0,
    0x10F5..=0x10F6,
    0x1501..=0x1503,
    0x150C..=0x150C,
    0x1525..=0x1525,
    0x153A..=0x153B,
    0x1559..=0x155A,
    0x156F..=0x1570,
    0x15A0..=0x15A3,
    0x15B7..=0x15B9,
    0x15BB..=0x15BE,
    0x15D6..=0x15D8,
    0x15DF..=0x15E3,
    0x15F4..=0x15F5,
    0x15F9..=0x15FC,
    0x1A1C..=0x1A1F,
    0x294C..=0x294C,
    0x550A..=0x5511,
    0x57A0..=0x57A1,
    0x57B3..=0x57B6,
    0x57B7..=0x57B9,
];

// Registers.
const CONTROL: u64 = 0x0000;
const STATUS: u64 = 0x0008;
const SEEN_INTERRUPTS: u64 = 0x00C0;
const NO_INTERRUPTS: u64 = 0x00D8;
const RECEIVE_CONTROL: u64 = 0x0100;
const SEND_CONTROL: u64 = 0x0400;
const SEND_GAP: u64 = 0x0410;
const RECEIVE_LIST: u64 = 0x2800;
const SEND_LIST: u64 = 0x3800;
const GROUPS: u64 = 0x5200;
const OWN_ADDRESS: u64 = 0x5400;

// Registers of a list of packets.
const LIST_SIZE: u64 = 0x08;
const LIST_START: u64 = 0x10;
const LIST_END: u64 = 0x18;

const RECEIVE_COUNT: usize = 32;
const SEND_COUNT: usize = 8;
/// The size of an entry in a list.
const ENTRY: usize = 16;

/// The card is done with this entry.
const DONE: u32 = 1 << 0;

pub fn is_supported(device: &Device) -> bool {
    const NETWORK: u8 = 2;
    let (maker, model) = device.model();
    device.kind()[0] == NETWORK
        && maker == INTEL
        && MODELS.iter().any(|models| models.contains(&model))
}

pub struct Card {
    registers: Registers,
    model: u16,
    address: HardwareAddress,
    received: [SharedPage; RECEIVE_COUNT],
    receive_list: SharedPage,
    next_received: usize,
    to_send: [SharedPage; SEND_COUNT],
    send_list: SharedPage,
    next_to_send: usize,
}

fn new_pages<const N: usize>() -> Result<[SharedPage; N], &'static str> {
    let mut pages = [const { None }; N];
    for page in &mut pages {
        *page = Some(SharedPage::new(true)?);
    }
    Ok(pages.map(|page| page.expect("all of them were just filled")))
}

impl Card {
    /// # Safety
    /// No other driver may use this device.
    pub unsafe fn open(device: &Device) -> Result<Self, &'static str> {
        const RESET: u32 = 1 << 26;
        const LINK_UP: u32 = 1 << 6;
        /// Everything that would fix the speed instead of negotiating it.
        const FORCE: u32 = 1 << 3 | 1 << 7 | 1 << 11 | 1 << 12 | 1 << 31;
        const IS_VALID: u32 = 1 << 31;

        const ON: u32 = 1 << 1;
        const FOR_EVERYONE: u32 = 1 << 15;
        const WITHOUT_CHECKSUM: u32 = 1 << 26;
        const FILL_UP_SHORT_ONES: u32 = 1 << 3;
        // Only matter for old networks, where cards had to share a cable.
        const TRIES: u32 = 0x0F << 4;
        const COLLISION_TIME: u32 = 0x40 << 12;

        // SAFETY: the caller promises that the device is ours. The lists are
        // complete before the card gets to know them.
        unsafe {
            let registers = device.open(0)?;
            // The firmware put the address there.
            let low = registers.read(OWN_ADDRESS);
            let high = registers.read(OWN_ADDRESS + 4);

            registers.write(NO_INTERRUPTS, u32::MAX);
            registers.write(RECEIVE_CONTROL, 0);
            registers.write(SEND_CONTROL, 0);
            task::sleep(10);
            registers.write(CONTROL, registers.read(CONTROL) | RESET);
            // It must not be asked anything right after that.
            task::sleep(20);
            if !task::poll_for(500, || registers.read(CONTROL) & RESET == 0) {
                return Err("the network card does not start again");
            }
            registers.write(NO_INTERRUPTS, u32::MAX);
            registers.read(SEEN_INTERRUPTS);
            registers.write(CONTROL, registers.read(CONTROL) & !FORCE | LINK_UP);

            // Resetting usually brings the address back.
            let (low, high) = if high & IS_VALID != 0 {
                (low, high)
            } else {
                (registers.read(OWN_ADDRESS), registers.read(OWN_ADDRESS + 4))
            };
            let [a, b, c, d] = low.to_le_bytes();
            let [e, f, ..] = high.to_le_bytes();
            let address = [a, b, c, d, e, f];
            if matches!(address, [0, 0, 0, 0, 0, 0] | [0xFF, ..]) {
                return Err("the network card has no address");
            }
            registers.write(OWN_ADDRESS, low);
            registers.write(OWN_ADDRESS + 4, high & 0xFFFF | IS_VALID);
            for group in 0..128 {
                registers.write(GROUPS + group * 4, 0);
            }

            let card = Self {
                registers,
                model: device.model().1,
                address,
                received: new_pages()?,
                receive_list: SharedPage::new(true)?,
                next_received: 0,
                to_send: new_pages()?,
                send_list: SharedPage::new(true)?,
                next_to_send: 0,
            };
            for (i, page) in card.received.iter().enumerate() {
                card.receive_list.write(i * ENTRY, page.address());
            }
            for (i, page) in card.to_send.iter().enumerate() {
                card.send_list.write(i * ENTRY, page.address());
                card.send_list.write(i * ENTRY + 12, DONE);
            }
            for (offset, list, count) in [
                (RECEIVE_LIST, &card.receive_list, RECEIVE_COUNT),
                (SEND_LIST, &card.send_list, SEND_COUNT),
            ] {
                registers.write_long(offset, list.address());
                registers.write(offset + LIST_SIZE, (count * ENTRY) as u32);
                registers.write(offset + LIST_START, 0);
                registers.write(offset + LIST_END, 0);
            }
            registers.write(RECEIVE_CONTROL, ON | FOR_EVERYONE | WITHOUT_CHECKSUM);
            // One entry stays free, or a full list would look like an empty one.
            registers.write(RECEIVE_LIST + LIST_END, RECEIVE_COUNT as u32 - 1);
            // The usual distance between packets.
            registers.write(SEND_GAP, 0x0060_200A);
            let settings = FILL_UP_SHORT_ONES | TRIES | COLLISION_TIME;
            registers.write(SEND_CONTROL, ON | settings);
            Ok(card)
        }
    }
}

impl Driver for Card {
    fn name(&self) -> Text {
        let mut text = Text::EMPTY;
        let _ = write!(text, "Intel {:04x}", self.model);
        text
    }

    fn address(&self) -> HardwareAddress {
        self.address
    }

    fn is_connected(&self) -> bool {
        const LINK_UP: u32 = 1 << 1;
        let status = self.registers.read(STATUS);
        // It is all ones if the card does not answer any more.
        status != u32::MAX && status & LINK_UP != 0
    }

    fn send(&mut self, packet: &[u8]) -> bool {
        const IS_WHOLE: u32 = 1 << 24;
        const ADD_CHECKSUM: u32 = 1 << 25;
        const REPORT: u32 = 1 << 27;

        let place = self.next_to_send;
        let state: u32 = self.send_list.read(place * ENTRY + 12);
        if state & DONE == 0 || packet.len() > FRAME_CAPACITY {
            return false;
        }
        self.to_send[place].copy_from(packet);
        let command = packet.len() as u32 | IS_WHOLE | ADD_CHECKSUM | REPORT;
        self.send_list.write(place * ENTRY + 12, 0u32);
        self.send_list.write(place * ENTRY + 8, command);
        self.next_to_send = (place + 1) % SEND_COUNT;
        // SAFETY: the entry is complete.
        unsafe {
            let end = self.next_to_send as u32;
            self.registers.write(SEND_LIST + LIST_END, end);
        }
        true
    }

    fn receive(&mut self, buffer: &mut [u8; FRAME_CAPACITY]) -> Option<usize> {
        const IS_WHOLE: u32 = 1 << 1;
        const ERRORS: u32 = 0xFF00;

        // Damaged packets, and ones that are too long, get left out.
        for _ in 0..RECEIVE_COUNT {
            let place = self.next_received;
            let state: u32 = self.receive_list.read(place * ENTRY + 12);
            if state & DONE == 0 {
                return None;
            }
            fence(Ordering::SeqCst);
            let length: u16 = self.receive_list.read(place * ENTRY + 8);
            let length = usize::from(length);
            let is_good = state & (IS_WHOLE | ERRORS) == IS_WHOLE && length <= FRAME_CAPACITY;
            if is_good {
                self.received[place].copy_to(&mut buffer[..length]);
            }
            self.receive_list.write(place * ENTRY + 8, 0u64);
            self.next_received = (place + 1) % RECEIVE_COUNT;
            // SAFETY: the card may use this entry again.
            unsafe {
                let end = place as u32;
                self.registers.write(RECEIVE_LIST + LIST_END, end);
            }
            if is_good {
                return Some(length);
            }
        }
        None
    }
}

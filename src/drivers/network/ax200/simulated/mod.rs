//! A simulated card, because no virtual machine has one. It checks that the
//! driver does everything in the right order, and that all messages have the
//! right size. What it cannot show is whether a real card agrees.

mod card;
mod test;
pub use test::self_test;

use super::Card;
use super::firmware;
use super::messages::Kind;
use super::registers::{self, Bus};
use crate::drivers::network::{HardwareAddress, RADIO_CAPACITY};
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

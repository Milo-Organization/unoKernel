//! USB network adapters that follow the standard for them, called CDC Ethernet.
//! Many adapters do, and so do some phones and small computers.
//!
//! Only the task for USB talks to them. It exchanges packets with the rest of
//! the kernel through queues.

use super::controller::{Controller, Failure};
use super::description::{BULK, Interface, interfaces};
use super::device::Function;
use crate::drivers::network::{FRAME_CAPACITY, HardwareAddress};
use crate::drivers::pci::SharedPage;
use crate::process::task;
use crate::util::sync::SpinLock;
use core::sync::atomic::{AtomicU64, Ordering};

pub const CLASS: [u8; 3] = [2, 6, 0];

pub const MAX_ADAPTERS: usize = 2;

/// What the driver knows about an adapter.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Properties {
    /// Never used again, not even for the same adapter.
    pub id: u64,
    pub address: HardwareAddress,
}

/// All adapters that are connected right now.
static ADAPTERS: SpinLock<[Option<Properties>; MAX_ADAPTERS]> = SpinLock::new([None; MAX_ADAPTERS]);
static LAST_ID: AtomicU64 = AtomicU64::new(0);

/// Packets that wait for someone. Some get lost if there are too many, which is
/// normal in networks.
struct Queue {
    packets: [[u8; FRAME_CAPACITY]; Self::LENGTH],
    lengths: [usize; Self::LENGTH],
    start: usize,
    count: usize,
}

impl Queue {
    const LENGTH: usize = 16;

    const fn new() -> Self {
        Self {
            packets: [[0; FRAME_CAPACITY]; Self::LENGTH],
            lengths: [0; Self::LENGTH],
            start: 0,
            count: 0,
        }
    }

    fn push(&mut self, packet: &[u8]) -> bool {
        if self.count == Self::LENGTH || packet.len() > FRAME_CAPACITY {
            return false;
        }
        let place = (self.start + self.count) % Self::LENGTH;
        self.packets[place][..packet.len()].copy_from_slice(packet);
        self.lengths[place] = packet.len();
        self.count += 1;
        true
    }

    fn pop(&mut self, buffer: &mut [u8; FRAME_CAPACITY]) -> Option<usize> {
        self.count = self.count.checked_sub(1)?;
        let (place, length) = (self.start, self.lengths[self.start]);
        buffer[..length].copy_from_slice(&self.packets[place][..length]);
        self.start = (self.start + 1) % Self::LENGTH;
        Some(length)
    }
}

static RECEIVED: [SpinLock<Queue>; MAX_ADAPTERS] =
    [const { SpinLock::new(Queue::new()) }; MAX_ADAPTERS];
static TO_SEND: [SpinLock<Queue>; MAX_ADAPTERS] =
    [const { SpinLock::new(Queue::new()) }; MAX_ADAPTERS];

pub fn adapters() -> [Option<Properties>; MAX_ADAPTERS] {
    *ADAPTERS.lock()
}

fn place_of(id: u64) -> Option<usize> {
    let adapters = adapters();
    adapters
        .iter()
        .position(|adapter| adapter.is_some_and(|adapter| adapter.id == id))
}

pub fn send(id: u64, packet: &[u8]) -> bool {
    let is_queued = place_of(id).is_some_and(|place| TO_SEND[place].lock().push(packet));
    task::notify();
    is_queued
}

pub fn receive(id: u64, buffer: &mut [u8; FRAME_CAPACITY]) -> Option<usize> {
    RECEIVED[place_of(id)?].lock().pop(buffer)
}

pub fn has_work() -> bool {
    TO_SEND.iter().any(|queue| queue.lock().count > 0)
}

/// How to reach an adapter.
pub struct Adapter {
    id: u64,
    pub input: u8,
    output: u8,
}

impl Adapter {
    /// The adapter is gone.
    pub fn remove(&self) {
        for adapter in ADAPTERS.lock().iter_mut() {
            *adapter = adapter.filter(|adapter| adapter.id != self.id);
        }
    }

    pub fn receive(&self, page: &SharedPage, length: usize) {
        let mut packet = [0; FRAME_CAPACITY];
        if let (Some(place), Some(packet)) = (place_of(self.id), packet.get_mut(..length)) {
            page.copy_to(packet);
            RECEIVED[place].lock().push(packet);
        }
    }
}

/// Reads the address from the text that the device has for it.
fn parse_address(text: &[u8]) -> Option<HardwareAddress> {
    let mut address = [0; 6];
    for (i, byte) in address.iter_mut().enumerate() {
        for j in 0..2 {
            // It has a header, and then two bytes for each character.
            let character = char::from(*text.get(2 + (i * 2 + j) * 2)?);
            *byte = *byte << 4 | character.to_digit(16)? as u8;
        }
    }
    Some(address)
}

impl Controller {
    pub fn set_up_network(
        &mut self,
        number: u8,
        interface: &Interface,
        description: &[u8],
    ) -> Result<(), Failure> {
        const DETAILS: u8 = 0x24;
        const UNION: u8 = 6;
        const ETHERNET: u8 = 15;
        const TEXT: u8 = 3;
        /// Packets for us, and for everyone.
        const WANTED: u8 = 0b1100;

        let detail = |kind: u8, offset: usize| {
            let mut details = interface.details(DETAILS);
            details
                .find(|part| part.get(2) == Some(&kind))
                .and_then(|part| part.get(offset).copied())
        };
        // The data goes through another interface, which starts out turned off.
        let (Some(data), Some(address)) = (detail(UNION, 4), detail(ETHERNET, 3)) else {
            return Err(Failure::Nonsense);
        };
        let data = interfaces(description)
            .find(|i| i.number == data && i.endpoint(BULK, true).is_some())
            .ok_or(Failure::Nonsense)?;

        // In English, which is the language that everything has.
        self.request(number, [0x80, 6, address, TEXT, 0x09, 0x04, 26, 0])?;
        let text: [u8; 26] = self.device(number)?.buffer.read(0);
        let address = parse_address(&text).ok_or(Failure::Nonsense)?;

        let (input, output) = self.open_bulk_pipes(number, &data)?;
        self.request(number, [0x01, 11, data.setting, 0, data.number, 0, 0, 0])?;
        // Not all of them can be told what to leave out.
        let _ = self.request(number, [0x21, 0x43, WANTED, 0, interface.number, 0, 0, 0]);

        let id = LAST_ID.fetch_add(1, Ordering::Relaxed) + 1;
        let adapter = Adapter { id, input, output };
        self.device(number)?.add(Function::Network(adapter))?;
        {
            let mut adapters = ADAPTERS.lock();
            let place = adapters.iter().position(Option::is_none);
            let place = place.ok_or(Failure::NoMemory)?;
            RECEIVED[place].lock().count = 0;
            TO_SEND[place].lock().count = 0;
            adapters[place] = Some(Properties { id, address });
        }
        self.listen(number, input)
    }

    /// Sends the next packet through each adapter that is not busy.
    pub fn send_packets(&mut self) {
        for number in 1..=super::controller::MAX_DEVICES as u8 {
            let Ok(device) = self.device(number) else {
                continue;
            };
            let adapter = device.functions.iter().flatten().find_map(|f| match f {
                Function::Network(adapter) => Some((adapter.id, adapter.output)),
                _ => None,
            });
            let Some((id, output)) = adapter else {
                continue;
            };
            let (Some(place), Ok(pipe)) = (place_of(id), device.pipe(output)) else {
                continue;
            };
            let has_failed = pipe.result == Some(Err(()));
            if pipe.is_busy() {
                continue;
            }
            let mut packet = [0; FRAME_CAPACITY];
            let Some(length) = TO_SEND[place].lock().pop(&mut packet) else {
                continue;
            };
            pipe.page.copy_from(&packet[..length]);
            if has_failed && self.clear_error(number, output).is_err() {
                continue;
            }
            let _ = self.send(number, output, length);
        }
    }
}

pub fn self_test() {
    let mut text = [0; 26];
    for (i, character) in "525400123aBc".bytes().enumerate() {
        text[2 + i * 2] = character;
    }
    let address = [0x52, 0x54, 0x00, 0x12, 0x3A, 0xBC];
    assert_eq!(parse_address(&text), Some(address));
    assert_eq!(parse_address(&text[..25]), Some(address));
    assert_eq!(parse_address(&text[..24]), None);
    text[2] = b'x';
    assert_eq!(parse_address(&text), None);
}

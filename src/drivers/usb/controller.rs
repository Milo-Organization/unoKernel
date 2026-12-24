//! The xHCI controller, which all newer PCs have for their USB ports.
//!
//! The kernel and the controller talk through rings in memory. The kernel puts
//! commands and transfers into some, and the controller reports in another one
//! what happened. The entries are 16 bytes long, and one bit of them says which
//! ones are new.

use super::device::Device;
use crate::drivers::pci::{self, Kind, Registers, SharedPage};
use crate::memory::frames::FRAME_SIZE;
use crate::process::task;
use core::sync::atomic::{AtomicUsize, Ordering, fence};

pub const KIND: Kind = [0x0C, 0x03, 0x30];

/// Enough for a few hubs and keyboards. Other devices only need a place for a
/// moment, while finding out what they are.
pub const MAX_DEVICES: usize = 16;

// Registers for operating the controller.
const COMMAND: u64 = 0x00;
const STATE: u64 = 0x04;
const PAGE_SIZES: u64 = 0x08;
const COMMAND_RING: u64 = 0x18;
const CONTEXTS: u64 = 0x30;
const SETTINGS: u64 = 0x38;
const PORTS: u64 = 0x400;

const RUN: u32 = 1 << 0;
const RESET: u32 = 1 << 1;

const HAS_STOPPED: u32 = 1 << 0;
const HAS_FAILED: u32 = 1 << 2;
const NOT_READY: u32 = 1 << 11;

// Kinds of entries in the rings.
const SETUP: u32 = 2 << 10;
const DATA: u32 = 3 << 10;
const STATUS: u32 = 4 << 10;
const LINK: u32 = 6 << 10;
const ENABLE_DEVICE: u32 = 9 << 10;
const DISABLE_DEVICE: u32 = 10 << 10;
pub const ADDRESS_DEVICE: u32 = 11 << 10;
pub const CONFIGURE: u32 = 12 << 10;
pub const EVALUATE: u32 = 13 << 10;
const RESET_ENDPOINT: u32 = 14 << 10;
const STOP_ENDPOINT: u32 = 15 << 10;
const SET_POSITION: u32 = 16 << 10;
const TRANSFER_EVENT: u32 = 32;
const COMMAND_EVENT: u32 = 33;

const FROM_DEVICE: u32 = 1 << 16;
const REPORT_WHEN_DONE: u32 = 1 << 5;

// Results.
const SUCCESS: u8 = 1;
const SHORT_PACKET: u8 = 13;

type Entry = [u32; 4];

const RING_LENGTH: usize = 256;

/// How many events there have been, for the tests.
pub static EVENTS_SEEN: AtomicUsize = AtomicUsize::new(0);

/// A ring that the kernel fills.
pub struct Ring {
    page: SharedPage,
    next: usize,
    /// The value that marks new entries. It changes with every round.
    cycle: bool,
}

impl Ring {
    pub fn new(long_addresses: bool) -> Result<Self, &'static str> {
        Ok(Self {
            page: SharedPage::new(long_addresses)?,
            next: 0,
            cycle: true,
        })
    }

    /// Where the next entry goes, in the form that the controller wants.
    pub fn position(&self) -> u64 {
        (self.page.address() + self.next as u64 * 16) | u64::from(self.cycle)
    }

    fn write(&self, place: usize, entry: Entry) {
        let [a, b, c, d] = entry;
        self.page.write(place * 16, [a, b, c]);
        // The entry counts from here on, so this has to go last.
        fence(Ordering::SeqCst);
        self.page.write(place * 16 + 12, d | u32::from(self.cycle));
    }

    /// Adds an entry, and returns its address.
    pub fn push(&mut self, entry: Entry) -> u64 {
        let address = self.page.address() + self.next as u64 * 16;
        self.write(self.next, entry);
        self.next += 1;
        if self.next == RING_LENGTH - 1 {
            // The last one leads back to the start, and changes the mark.
            const SWITCH_CYCLE: u32 = 1 << 1;
            let start = self.page.address();
            self.write(
                self.next,
                [start as u32, (start >> 32) as u32, 0, LINK | SWITCH_CYCLE],
            );
            self.next = 0;
            self.cycle = !self.cycle;
        }
        address
    }

    /// # Safety
    /// The controller must not use the ring any more.
    pub unsafe fn free(self) {
        unsafe { self.page.free() };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The device or the controller reports a problem.
    Refused,
    NoAnswer,
    NoMemory,
    /// The device says something that makes no sense.
    Nonsense,
}

impl From<&'static str> for Failure {
    /// Shared pages are the only thing that fails like this.
    fn from(_: &'static str) -> Self {
        Self::NoMemory
    }
}

/// They are too big to move around, so they stay where the kernel has a place for
/// them.
pub type Devices = [Option<Device>; MAX_DEVICES];

pub struct Controller {
    operation: Registers,
    /// The part of the registers that is about the event ring.
    interrupter: Registers,
    doorbells: Registers,
    pub long_addresses: bool,
    /// How big the descriptions of devices are, 32 or 64 bytes for each part.
    pub context_size: usize,
    pub port_count: u8,
    /// Leads to the description of each device.
    pub contexts: SharedPage,
    commands: Ring,
    events: SharedPage,
    next_event: usize,
    event_cycle: bool,
    /// The address, result and device of the last command that finished.
    finished_command: Option<(u64, u8, u8)>,
    /// The controller stopped working, and nothing uses it any more.
    pub is_lost: bool,
    /// The number that the controller gives to a device is one more than its
    /// index here.
    pub devices: &'static mut Devices,
}

impl Controller {
    /// Takes a controller over from the firmware and starts it.
    ///
    /// # Safety
    /// No other driver may use this device.
    pub unsafe fn start(
        device: &pci::Device,
        devices: &'static mut Devices,
    ) -> Result<Self, &'static str> {
        const LONG_ADDRESSES: u32 = 1 << 0;
        const LONG_CONTEXTS: u32 = 1 << 2;

        // SAFETY: the caller promises that the device is ours, and everything
        // written here follows the xHCI specification.
        unsafe {
            let registers = device.open(0)?;
            let part = |offset: u32| {
                registers
                    .after(offset.into())
                    .ok_or("its registers make no sense")
            };
            let operation = part(registers.read(0x00) & 0xFF)?;
            let structure = registers.read(0x04);
            let more_structure = registers.read(0x08);
            let abilities = registers.read(0x10);
            let doorbells = part(registers.read(0x14) & !0b11)?;
            let interrupter = part((registers.read(0x18) & !0b1_1111) + 0x20)?;
            take_from_firmware(&registers, abilities >> 16);

            operation.write(COMMAND, operation.read(COMMAND) & !RUN);
            if !task::poll_for(200, || operation.read(STATE) & HAS_STOPPED != 0) {
                return Err("it does not stop");
            }
            operation.write(COMMAND, RESET);
            // Some need a moment before anything may read their registers.
            task::sleep(10);
            if !task::poll_for(2000, || {
                operation.read(COMMAND) & RESET == 0 && operation.read(STATE) & NOT_READY == 0
            }) {
                return Err("it does not get ready");
            }
            if operation.read(PAGE_SIZES) & 1 == 0 {
                return Err("it needs bigger pages");
            }

            let long_addresses = abilities & LONG_ADDRESSES != 0;
            let contexts = SharedPage::new(long_addresses)?;
            let extra_pages = (more_structure >> 21 & 0x1F) << 5 | more_structure >> 27;
            if extra_pages > 0 {
                let list = give_extra_pages(extra_pages as usize, long_addresses)?;
                contexts.write(0, list.address());
            }
            let commands = Ring::new(long_addresses)?;
            let events = SharedPage::new(long_addresses)?;
            // A list with one entry, which says where the event ring is.
            let list = SharedPage::new(long_addresses)?;
            list.write(0, events.address());
            list.write(8, RING_LENGTH as u32);

            operation.write(SETTINGS, (structure & 0xFF).min(MAX_DEVICES as u32));
            operation.write_long(CONTEXTS, contexts.address());
            operation.write_long(COMMAND_RING, commands.position());
            interrupter.write(0x08, 1);
            interrupter.write_long(0x18, events.address());
            interrupter.write_long(0x10, list.address());
            operation.write(COMMAND, RUN);
            if !task::poll_for(200, || operation.read(STATE) & HAS_STOPPED == 0) {
                return Err("it does not start");
            }
            Ok(Self {
                operation,
                interrupter,
                doorbells,
                long_addresses,
                context_size: if abilities & LONG_CONTEXTS != 0 {
                    64
                } else {
                    32
                },
                port_count: (structure >> 24) as u8,
                contexts,
                commands,
                events,
                next_event: 0,
                event_cycle: true,
                finished_command: None,
                is_lost: false,
                devices,
            })
        }
    }

    /// The state of a port. They are numbered from 1.
    pub fn read_port(&self, port: u8) -> u32 {
        self.operation.read(PORTS + (u64::from(port) - 1) * 16)
    }

    /// Sets bits of a port's state. For most of them, that means to do something
    /// or to clear them, so all others have to stay out of it.
    pub fn write_port(&self, port: u8, bits: u32) {
        /// Power, lights, and what may wake the device up.
        const SETTINGS: u32 = 0x0E00_C200;
        let value = self.read_port(port) & SETTINGS | bits;
        // SAFETY: this only affects the port, which is ours.
        unsafe {
            self.operation
                .write(PORTS + (u64::from(port) - 1) * 16, value)
        };
    }

    fn ring_doorbell(&self, device: u8, endpoint: u8) {
        // SAFETY: the entries that this leads to are complete.
        unsafe {
            self.doorbells.write(u64::from(device) * 4, endpoint.into());
        }
    }

    /// Handles everything that the controller has reported.
    pub fn handle_events(&mut self) {
        /// Tells the controller that it may report more.
        const HANDLED: u64 = 1 << 3;

        let mut count = 0;
        loop {
            let offset = self.next_event * 16;
            let kind: u32 = self.events.read(offset + 12);
            if (kind & 1 != 0) != self.event_cycle || count > RING_LENGTH {
                break;
            }
            // Only look at the rest after knowing that it is there.
            fence(Ordering::SeqCst);
            let address: u64 = self.events.read(offset);
            let state: u32 = self.events.read(offset + 8);
            let (result, rest) = ((state >> 24) as u8, state as usize & 0xFF_FFFF);
            let device = (kind >> 24) as u8;
            match kind >> 10 & 0x3F {
                COMMAND_EVENT => self.finished_command = Some((address, result, device)),
                TRANSFER_EVENT => {
                    let is_success = matches!(result, SUCCESS | SHORT_PACKET);
                    let endpoint = (kind >> 16 & 0x1F) as u8;
                    self.finish_transfer(device, endpoint, is_success, rest);
                }
                _ => {}
            }
            self.next_event += 1;
            if self.next_event == RING_LENGTH {
                self.next_event = 0;
                self.event_cycle = !self.event_cycle;
            }
            count += 1;
        }
        EVENTS_SEEN.fetch_add(count, Ordering::Relaxed);
        if count > 0 {
            let position = self.events.address() + self.next_event as u64 * 16;
            // SAFETY: this says how far the kernel has read.
            unsafe { self.interrupter.write_long(0x18, position | HANDLED) };
        }
        if self.operation.read(STATE) & HAS_FAILED != 0 {
            self.is_lost = true;
        }
    }

    /// `rest` is how much was left when a transfer ended.
    fn finish_transfer(&mut self, number: u8, endpoint: u8, is_success: bool, rest: usize) {
        let index = usize::from(number).wrapping_sub(1);
        let Some(device) = self.devices.get_mut(index).and_then(Option::as_mut) else {
            return;
        };
        if endpoint == 1 {
            device.control_result = Some(is_success);
            return;
        }
        let mut pipes = device.pipes.iter_mut().flatten();
        let Some(pipe) = pipes.find(|pipe| pipe.endpoint == endpoint) else {
            return;
        };
        pipe.finish(is_success, rest);
        let mut functions = device.functions.iter_mut().flatten();
        let function = functions.find(|function| function.input() == Some(endpoint));
        if let (Some(function), Some(Ok(length))) = (function, pipe.result) {
            function.receive(&pipe.page, length);
            let _ = self.listen(number, endpoint);
        }
    }

    /// Runs a command, and returns the number of the device that it was about.
    fn run(&mut self, entry: Entry) -> Result<u8, Failure> {
        if self.is_lost {
            return Err(Failure::NoAnswer);
        }
        let address = self.commands.push(entry);
        self.ring_doorbell(0, 0);
        let mut answer = None;
        task::poll_for(2000, || {
            self.handle_events();
            answer = self.finished_command.filter(|&(of, ..)| of == address);
            answer.is_some() || self.is_lost
        });
        match answer {
            Some((_, SUCCESS, device)) => Ok(device),
            Some(_) => Err(Failure::Refused),
            None => {
                self.is_lost = true;
                Err(Failure::NoAnswer)
            }
        }
    }

    /// Asks for a number for a new device.
    pub fn enable_device(&mut self) -> Result<u8, Failure> {
        let number = self.run([0, 0, 0, ENABLE_DEVICE])?;
        if (1..=MAX_DEVICES as u8).contains(&number) {
            Ok(number)
        } else {
            Err(Failure::Nonsense)
        }
    }

    /// Makes the controller forget a device, and frees its memory.
    pub fn disable_device(&mut self, number: u8) {
        let result = self.run([0, 0, 0, DISABLE_DEVICE | u32::from(number) << 24]);
        let device = self.devices[usize::from(number) - 1].take();
        // If this did not work, the controller may still use the memory.
        if result.is_ok() {
            self.contexts.write(usize::from(number) * 8, 0u64);
            if let Some(device) = device {
                // SAFETY: the controller just agreed to forget it.
                unsafe { device.free() };
            }
        }
    }

    /// Runs one of the commands that take a new description of the device.
    pub fn describe_device(&mut self, kind: u32, number: u8) -> Result<(), Failure> {
        let device = self.device(number)?;
        let address = device.input.address();
        let entry = [
            address as u32,
            (address >> 32) as u32,
            0,
            kind | u32::from(number) << 24,
        ];
        self.run(entry).map(|_| ())
    }

    pub fn device(&mut self, number: u8) -> Result<&mut Device, Failure> {
        self.devices[usize::from(number) - 1]
            .as_mut()
            .ok_or(Failure::Refused)
    }

    /// Sends a request to the device, and moves up to a page of data to or from
    /// its buffer.
    pub fn request(&mut self, number: u8, request: [u8; 8]) -> Result<(), Failure> {
        const DATA_IN_ENTRY: u32 = 1 << 6;

        let [a, b, c, d, e, f, length_low, length_high] = request;
        let length = u16::from_le_bytes([length_low, length_high]);
        let is_input = request[0] & 0x80 != 0;
        let device = self.device(number)?;
        let kind = match (length, is_input) {
            (0, _) => 0,
            (_, false) => 2 << 16,
            (_, true) => 3 << 16,
        };
        device.control.push([
            u32::from_le_bytes([a, b, c, d]),
            u32::from_le_bytes([e, f, length_low, length_high]),
            8,
            SETUP | DATA_IN_ENTRY | kind,
        ]);
        if length > 0 {
            if is_input {
                device.buffer.clear();
            }
            let address = device.buffer.address();
            let direction = if is_input { FROM_DEVICE } else { 0 };
            device.control.push([
                address as u32,
                (address >> 32) as u32,
                length.into(),
                DATA | direction,
            ]);
        }
        // The confirmation goes the other way.
        let direction = if length > 0 && is_input {
            0
        } else {
            FROM_DEVICE
        };
        device
            .control
            .push([0, 0, 0, STATUS | REPORT_WHEN_DONE | direction]);
        device.control_result = None;
        self.ring_doorbell(number, 1);

        let mut result = None;
        task::poll_for(2000, || {
            self.handle_events();
            result = self.device(number).ok().and_then(|d| d.control_result);
            result.is_some() || self.is_lost
        });
        match result {
            Some(true) => Ok(()),
            Some(false) => {
                self.recover(number, 1)?;
                Err(Failure::Refused)
            }
            None => {
                self.cancel(number, 1)?;
                Err(Failure::NoAnswer)
            }
        }
    }

    /// Moves data between the page of an endpoint and the device. Returns how
    /// much that was, which can be less for input.
    pub fn transfer(&mut self, number: u8, endpoint: u8, length: usize) -> Result<usize, Failure> {
        const PATIENCE: u64 = 10_000;

        self.device(number)?.pipe(endpoint)?.queue(length);
        self.ring_doorbell(number, endpoint);
        let mut result = None;
        task::poll_for(PATIENCE, || {
            self.handle_events();
            let device = self.device(number).ok();
            result = device.and_then(|device| device.pipe(endpoint).ok()?.result);
            result.is_some() || self.is_lost
        });
        match result {
            Some(Ok(length)) => Ok(length),
            Some(Err(())) => {
                self.clear_error(number, endpoint)?;
                Err(Failure::Refused)
            }
            None => {
                self.cancel(number, endpoint)?;
                Err(Failure::NoAnswer)
            }
        }
    }

    /// Gives up on what an endpoint is doing.
    fn cancel(&mut self, number: u8, endpoint: u8) -> Result<(), Failure> {
        let target = u32::from(endpoint) << 16 | u32::from(number) << 24;
        let _ = self.run([0, 0, 0, STOP_ENDPOINT | target]);
        self.skip_transfers(number, endpoint)
    }

    /// Gets an endpoint going again after an error.
    pub fn recover(&mut self, number: u8, endpoint: u8) -> Result<(), Failure> {
        let target = u32::from(endpoint) << 16 | u32::from(number) << 24;
        self.run([0, 0, 0, RESET_ENDPOINT | target])?;
        self.skip_transfers(number, endpoint)
    }

    /// Makes the controller continue after everything that is in the ring.
    fn skip_transfers(&mut self, number: u8, endpoint: u8) -> Result<(), Failure> {
        let device = self.device(number)?;
        let position = match endpoint {
            1 => device.control.position(),
            _ => {
                let pipe = device.pipe(endpoint)?;
                pipe.forget();
                pipe.ring.position()
            }
        };
        let target = u32::from(endpoint) << 16 | u32::from(number) << 24;
        self.run([
            position as u32,
            (position >> 32) as u32,
            0,
            SET_POSITION | target,
        ])
        .map(|_| ())
    }

    /// Lets the controller fetch the next piece of data that the device sends by
    /// itself.
    pub fn listen(&mut self, number: u8, endpoint: u8) -> Result<(), Failure> {
        let pipe = self.device(number)?.pipe(endpoint)?;
        // A report can end with a full packet, but everything else can be longer.
        pipe.queue(match pipe.is_for_reports {
            true => pipe.packet_size,
            false => FRAME_SIZE as usize,
        });
        self.ring_doorbell(number, endpoint);
        Ok(())
    }

    /// Sends what is in the page of an endpoint without waiting for it.
    pub fn send(&mut self, number: u8, endpoint: u8, length: usize) -> Result<(), Failure> {
        let pipe = self.device(number)?.pipe(endpoint)?;
        pipe.queue(length);
        if length.is_multiple_of(pipe.packet_size) {
            // Only a packet that is not full shows where the data ends.
            pipe.queue(0);
        }
        self.ring_doorbell(number, endpoint);
        Ok(())
    }
}

/// Ends the firmware's own use of the controller. It can use it to make USB
/// keyboards look like PS/2 ones.
///
/// # Safety
/// The controller must be ours. `offset` must come from its registers.
unsafe fn take_from_firmware(registers: &Registers, offset: u32) {
    const FIRMWARE_OWNS: u32 = 1 << 16;
    const KERNEL_OWNS: u32 = 1 << 24;
    /// Clears old calls to the firmware, and turns off new ones.
    const NO_CALLS: u32 = 0xE000_0000;

    let mut offset = u64::from(offset) * 4;
    // Damaged lists could go in circles.
    for _ in 0..64 {
        if offset == 0 || registers.after(offset + 8).is_none() {
            break;
        }
        let entry = registers.read(offset);
        if entry & 0xFF == 1 {
            // SAFETY: the caller promises that this is right.
            unsafe {
                registers.write(offset, entry | KERNEL_OWNS);
                task::poll_for(2000, || registers.read(offset) & FIRMWARE_OWNS == 0);
                registers.write(offset, registers.read(offset) & !FIRMWARE_OWNS);
                registers.write(offset + 4, NO_CALLS);
            }
        }
        match u64::from(entry >> 8 & 0xFF) * 4 {
            0 => break,
            next => offset += next,
        }
    }
}

/// Some controllers want memory of their own. Returns the list of its pages.
fn give_extra_pages(count: usize, long_addresses: bool) -> Result<SharedPage, &'static str> {
    if count > 512 {
        return Err("it wants too much memory");
    }
    let list = SharedPage::new(long_addresses)?;
    for i in 0..count {
        // The page belongs to the controller from now on.
        list.write(i * 8, SharedPage::new(long_addresses)?.address());
    }
    Ok(list)
}

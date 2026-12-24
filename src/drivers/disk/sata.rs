//! SATA disks, on controllers that follow the AHCI standard. That is nearly all
//! of them.

use super::{Direction, Disk, Driver, Failure, Properties};
use crate::drivers::pci::{Device, Kind, Registers, SharedPage};
use crate::process::task;
use crate::util::text::Text;

pub const KIND: Kind = [0x01, 0x06, 0x01];

// Registers of the controller.
const ABILITIES: u64 = 0x00;
const CONTROL: u64 = 0x04;
const PORTS: u64 = 0x0C;
const MORE_ABILITIES: u64 = 0x24;
const HANDOVER: u64 = 0x28;

// Registers of a port, which is where one disk is connected.
const COMMAND_LIST: u64 = 0x00;
const RECEIVED: u64 = 0x08;
const INTERRUPTS: u64 = 0x10;
const INTERRUPTS_ON: u64 = 0x14;
const COMMAND: u64 = 0x18;
const DISK_STATE: u64 = 0x20;
const SIGNATURE: u64 = 0x24;
const LINK_STATE: u64 = 0x28;
const LINK_CONTROL: u64 = 0x2C;
const LINK_ERRORS: u64 = 0x30;
const RUNNING: u64 = 0x38;

// Bits of `COMMAND`.
const START: u32 = 1 << 0;
const SPIN_UP: u32 = 1 << 1;
const POWER_ON: u32 = 1 << 2;
const RECEIVE: u32 = 1 << 4;
const IS_RECEIVING: u32 = 1 << 14;
const IS_STARTED: u32 = 1 << 15;

// Bits of `DISK_STATE`.
const HAS_ERROR: u32 = 1 << 0;
const WANTS_DATA: u32 = 1 << 3;
const IS_BUSY: u32 = 1 << 7;

/// The bits of `INTERRUPTS` that mean that something went wrong.
const ERRORS: u32 = 0x7D80_0010;

// Commands for the disk.
const IDENTIFY: u8 = 0xEC;
const READ: u8 = 0x25;
const WRITE: u8 = 0x35;
const FLUSH: u8 = 0xEA;

// Where things are in the page that a port shares with the kernel.
const LIST_OFFSET: usize = 0;
const RECEIVED_OFFSET: usize = 0x400;
const TABLE_OFFSET: usize = 0x500;

pub struct Drive {
    port: Registers,
    /// The command list, the command, and what the disk sends back.
    shared: SharedPage,
}

/// Finds the disks on one controller.
///
/// # Safety
/// No other driver may use this device.
pub unsafe fn find_disks(device: &Device, add: &mut impl FnMut(Result<Disk, &'static str>)) {
    const LONG_ADDRESSES: u32 = 1 << 31;
    const AHCI: u32 = 1 << 31;
    const INTERRUPTS: u32 = 1 << 1;
    const CAN_HAND_OVER: u32 = 1 << 0;
    const FIRMWARE_OWNS: u32 = 1 << 0;
    const KERNEL_OWNS: u32 = 1 << 1;

    // SAFETY: the caller promises that the device is ours, and everything
    // written here follows the AHCI specification.
    unsafe {
        let registers = match device.open(5) {
            Ok(registers) => registers,
            Err(problem) => return add(Err(problem)),
        };
        if registers.read(MORE_ABILITIES) & CAN_HAND_OVER != 0 {
            registers.write(HANDOVER, registers.read(HANDOVER) | KERNEL_OWNS);
            task::poll_for(2000, || registers.read(HANDOVER) & FIRMWARE_OWNS == 0);
        }
        registers.write(CONTROL, registers.read(CONTROL) | AHCI);
        registers.write(CONTROL, registers.read(CONTROL) & !INTERRUPTS);
        let long_addresses = registers.read(ABILITIES) & LONG_ADDRESSES != 0;
        let ports = registers.read(PORTS);
        for number in (0..32).filter(|number| ports & 1 << number != 0) {
            let Some(port) = registers.after(0x100 + number * 0x80) else {
                break;
            };
            if let Some(disk) = open(port, long_addresses).transpose() {
                add(disk);
            }
        }
    }
}

/// Starts the disk on a port. Returns nothing if there is none.
///
/// # Safety
/// The port must be ours.
unsafe fn open(port: Registers, long_addresses: bool) -> Result<Option<Disk>, &'static str> {
    const CONNECTED: u32 = 3;
    const IS_DISK: u32 = 0x0000_0101;

    // SAFETY: the caller promises that the port is ours. It is stopped before
    // its memory changes.
    unsafe {
        let set = |bits: u32| port.write(COMMAND, port.read(COMMAND) | bits);
        let clear = |bits: u32| port.write(COMMAND, port.read(COMMAND) & !bits);
        // The firmware has been looking for disks already, so this is quick.
        set(SPIN_UP | POWER_ON);
        if !task::poll_for(50, || port.read(LINK_STATE) & 0xF == CONNECTED) {
            return Ok(None);
        }
        clear(START);
        let stopped = task::poll_for(1000, || port.read(COMMAND) & IS_STARTED == 0);
        clear(RECEIVE);
        if !(stopped && task::poll_for(1000, || port.read(COMMAND) & IS_RECEIVING == 0)) {
            return Err("it does not stop");
        }

        let shared = SharedPage::new(long_addresses)?;
        let address = shared.address();
        port.write_long(COMMAND_LIST, address + LIST_OFFSET as u64);
        port.write_long(RECEIVED, address + RECEIVED_OFFSET as u64);
        port.write(INTERRUPTS_ON, 0);
        // The link may not go to sleep, which would look like a problem.
        port.write(LINK_CONTROL, port.read(LINK_CONTROL) & !0xF00 | 0x300);
        port.write(LINK_ERRORS, u32::MAX);
        port.write(INTERRUPTS, u32::MAX);
        set(RECEIVE);
        // Hard disks may take a while to spin up.
        if !task::poll_for(15_000, || {
            port.read(DISK_STATE) & (IS_BUSY | WANTS_DATA) == 0
        }) {
            return Err("it does not get ready");
        }
        if port.read(SIGNATURE) != IS_DISK {
            clear(RECEIVE);
            if task::poll_for(1000, || port.read(COMMAND) & IS_RECEIVING == 0) {
                shared.free();
            }
            return Ok(None); // a DVD drive, for example
        }
        set(START);

        let mut drive = Drive { port, shared };
        let page = SharedPage::new(long_addresses)?;
        drive.run(IDENTIFY, 0, 0, Some((page.address(), 512)))?;
        let properties = parse_identity(&page.read(0)).ok_or("it is too old")?;
        Disk::new(super::Drive::Sata(drive), properties, page).map(Some)
    }
}

/// Reads what a disk says about itself.
fn parse_identity(words: &[u16; 256]) -> Option<Properties> {
    let has_long_numbers = words[83] & 1 << 10 != 0;
    if !has_long_numbers {
        return None;
    }
    // The letters of each pair are the wrong way around.
    let model = words[27..47].iter().flat_map(|word| word.to_be_bytes());
    let join = |words: &[u16]| {
        let digits = words.iter().rev();
        digits.fold(0u64, |number, &word| number << 16 | u64::from(word))
    };
    let has_sector_size = words[106] >> 12 & 0b1101 == 0b0101;
    Some(Properties {
        model: Text::new(model.map(char::from)),
        sectors: join(&words[100..104]),
        sector_size: if has_sector_size {
            usize::try_from(join(&words[117..119]) * 2).ok()?
        } else {
            512
        },
    })
}

impl Driver for Drive {
    fn kind(&self) -> &'static str {
        "SATA"
    }

    fn transfer(
        &mut self,
        sector: u64,
        sectors: u16,
        page: &SharedPage,
        direction: Direction,
    ) -> Result<(), Failure> {
        let command = match direction {
            Direction::Read => READ,
            Direction::Write => WRITE,
        };
        // SAFETY: the page is shared with the disk, and holds this many sectors.
        unsafe { self.run(command, sector, sectors, Some((page.address(), 4096))) }
    }

    fn flush(&mut self) -> Result<(), Failure> {
        // SAFETY: this command does not touch any memory.
        unsafe { self.run(FLUSH, 0, 0, None) }
    }
}

impl Drive {
    /// Sends a command and waits until it is done. `memory` is the address and
    /// size of the data.
    ///
    /// # Safety
    /// The disk must be allowed to use this memory, and the size must be enough.
    unsafe fn run(
        &mut self,
        command: u8,
        sector: u64,
        sectors: u16,
        memory: Option<(u64, u32)>,
    ) -> Result<(), Failure> {
        const COMMAND_LENGTH: u32 = 5;
        const IS_WRITE: u32 = 1 << 6;

        let is_write = if command == WRITE { IS_WRITE } else { 0 };
        let pieces = u32::from(memory.is_some());
        let table = self.shared.address() + TABLE_OFFSET as u64;
        self.shared.write(
            LIST_OFFSET,
            [
                pieces << 16 | is_write | COMMAND_LENGTH,
                0,
                table as u32,
                (table >> 32) as u32,
            ],
        );
        let number = sector.to_le_bytes();
        let [count_low, count_high] = sectors.to_le_bytes();
        let message: [u8; 20] = [
            0x27, 0x80, command, 0, // from the PC to the disk
            number[0], number[1], number[2], 0x40, // sectors are numbered
            number[3], number[4], number[5], 0, //
            count_low, count_high, 0, 0, //
            0, 0, 0, 0,
        ];
        self.shared.write(TABLE_OFFSET, message);
        if let Some((address, size)) = memory {
            self.shared.write(
                TABLE_OFFSET + 0x80,
                [address as u32, (address >> 32) as u32, 0, size - 1],
            );
        }

        let port = &self.port;
        // SAFETY: the caller promises that the memory is fine, and the command
        // is complete.
        unsafe {
            port.write(INTERRUPTS, u32::MAX);
            port.write(RUNNING, 1);
        }
        let has_failed =
            || port.read(INTERRUPTS) & ERRORS != 0 || port.read(DISK_STATE) & HAS_ERROR != 0;
        if !task::poll_for(20_000, || port.read(RUNNING) & 1 == 0 || has_failed()) {
            return Err(Failure::NoAnswer);
        }
        if !has_failed() {
            return Ok(());
        }
        // The port stops after an error, and has to be started again.
        // SAFETY: the port is ours.
        unsafe {
            port.write(COMMAND, port.read(COMMAND) & !START);
            if !task::poll_for(1000, || port.read(COMMAND) & IS_STARTED == 0) {
                return Err(Failure::NoAnswer);
            }
            port.write(LINK_ERRORS, u32::MAX);
            port.write(INTERRUPTS, u32::MAX);
            port.write(COMMAND, port.read(COMMAND) | START);
        }
        Err(Failure::Refused)
    }
}

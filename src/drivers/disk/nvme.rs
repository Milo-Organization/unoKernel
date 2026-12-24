//! NVMe disks, which most newer PCs have.
//!
//! The kernel puts commands into a queue in memory, and the disk puts its
//! answers into another one. One pair of queues is for managing the disk, and
//! the other one is for its contents. There is only ever one command at a time.

use super::{Direction, Disk, Driver, Failure, Properties};
use crate::drivers::pci::{Device, Kind, Registers, SharedPage};
use crate::memory::frames::FRAME_SIZE;
use crate::process::task;
use crate::util::text::Text;

pub const KIND: Kind = [0x01, 0x08, 0x02];

// Registers.
const ABILITIES: u64 = 0x00;
const SETTINGS: u64 = 0x14;
const STATE: u64 = 0x1C;
const ADMIN_SIZES: u64 = 0x24;
const ADMIN_COMMANDS: u64 = 0x28;
const ADMIN_ANSWERS: u64 = 0x30;
const DOORBELLS: u64 = 0x1000;

const COMMAND_SIZE: usize = 64;
const ANSWER_SIZE: usize = 16;
/// Every disk has to support at least two.
const QUEUE_LENGTH: u16 = 2;

/// A command, as 16 numbers.
type Command = [u32; 16];

/// A queue for commands, and one for the answers to them.
struct Queue {
    number: u64,
    commands: SharedPage,
    answers: SharedPage,
    next: u16,
    /// The disk switches a bit in its answers each time it starts over at the
    /// beginning of the queue. That is how to tell the new ones from old ones.
    phase: bool,
}

impl Queue {
    fn new(number: u64) -> Result<Self, &'static str> {
        Ok(Self {
            number,
            commands: SharedPage::new(true)?,
            answers: SharedPage::new(true)?,
            next: 0,
            phase: true,
        })
    }

    /// Sends a command and waits until it is done.
    ///
    /// # Safety
    /// The disk must know this queue, and the command must only lead to memory
    /// that the disk may use.
    unsafe fn run(
        &mut self,
        registers: &Registers,
        doorbell_size: u64,
        command: &Command,
    ) -> Result<(), Failure> {
        let place = self.next;
        self.next = (self.next + 1) % QUEUE_LENGTH;
        self.commands
            .write(usize::from(place) * COMMAND_SIZE, *command);
        let doorbell = DOORBELLS + self.number * 2 * doorbell_size;
        // SAFETY: the caller promises that the command is fine.
        unsafe { registers.write(doorbell, self.next.into()) };

        let answer = usize::from(place) * ANSWER_SIZE;
        let state = || self.answers.read::<u32>(answer + 12) >> 16;
        if !task::poll_for(10_000, || (state() & 1 != 0) == self.phase) {
            return Err(Failure::NoAnswer);
        }
        let is_success = state() >> 1 == 0;
        self.phase ^= self.next == 0;
        // SAFETY: this tells the disk that the answer was read.
        unsafe { registers.write(doorbell + doorbell_size, self.next.into()) };
        is_success.then_some(()).ok_or(Failure::Refused)
    }
}

pub struct Drive {
    registers: Registers,
    doorbell_size: u64,
    queue: Queue,
    /// Which part of the disk to use. Nearly all of them have only one.
    namespace: u32,
}

/// # Safety
/// No other driver may use this device.
pub unsafe fn open(device: &Device) -> Result<Disk, &'static str> {
    const READY: u32 = 1 << 0;
    const FAILED: u32 = 1 << 1;
    const ON: u32 = 1 << 0;
    /// Log 2 of the sizes of commands and answers.
    const SIZES: u32 = 6 << 16 | 4 << 20;

    // SAFETY: the caller promises that the device is ours, and everything
    // written here follows the NVMe specification.
    unsafe {
        let registers = device.open(0)?;
        let abilities = registers.read_long(ABILITIES);
        if abilities == u64::MAX {
            return Err("it does not answer");
        }
        if abilities >> 48 & 0xF != 0 {
            return Err("it needs bigger pages");
        }
        let doorbell_size = 4 << (abilities >> 32 & 0xF);
        let patience = ((abilities >> 24 & 0xFF) * 500).max(1000);
        let wait_until_ready = |ready: bool| {
            let is_done = || {
                let state = registers.read(STATE);
                (state & READY != 0) == ready || state & FAILED != 0
            };
            if task::poll_for(patience, is_done) && registers.read(STATE) & FAILED == 0 {
                Ok(())
            } else {
                Err("it does not start")
            }
        };

        // Stop it, so that it forgets the firmware's queues.
        registers.write(SETTINGS, registers.read(SETTINGS) & !ON);
        let stopped = task::poll_for(patience, || registers.read(STATE) & READY == 0);
        if !stopped {
            return Err("it does not stop");
        }
        let mut admin = Queue::new(0)?;
        let last = u32::from(QUEUE_LENGTH) - 1;
        registers.write(ADMIN_SIZES, last << 16 | last);
        registers.write_long(ADMIN_COMMANDS, admin.commands.address());
        registers.write_long(ADMIN_ANSWERS, admin.answers.address());
        registers.write(SETTINGS, SIZES | ON);
        wait_until_ready(true)?;

        let page = SharedPage::new(true)?;
        let mut run = |command: Command| admin.run(&registers, doorbell_size, &command);
        let identify = |what: u32, namespace: u32| {
            let mut command = with_page([0; 16], page.address());
            (command[0], command[1], command[10]) = (0x06, namespace, what);
            command
        };
        run(identify(1, 0))?;
        let model = page.read::<[u8; 40]>(24);
        run(identify(2, 0))?;
        let namespace = page.read::<u32>(0);
        if namespace == 0 {
            return Err("it is empty");
        }
        run(identify(0, namespace))?;
        let sectors = page.read::<u64>(0);
        // The formats that the disk supports, and which one is in use.
        let format = page.read::<u8>(26);
        let format = usize::from(format & 0xF | format >> 1 & 0x30);
        let format = page.read::<u32>(128 + format * 4);
        if format & 0xFFFF != 0 {
            return Err("its sectors have extra data");
        }

        let queue = Queue::new(1)?;
        let mut create_answers = with_page([0; 16], queue.answers.address());
        create_answers[0] = 0x05;
        create_answers[10] = last << 16 | 1;
        create_answers[11] = 1; // the whole queue is in one piece
        run(create_answers)?;
        let mut create_commands = with_page([0; 16], queue.commands.address());
        create_commands[0] = 0x01;
        create_commands[10] = last << 16 | 1;
        create_commands[11] = 1 << 16 | 1; // answers go to queue 1
        run(create_commands)?;

        let drive = Drive {
            registers,
            doorbell_size,
            queue,
            namespace,
        };
        let properties = Properties {
            model: Text::new(model.map(char::from)),
            sectors,
            sector_size: 1usize.checked_shl(format >> 16 & 0xFF).unwrap_or(0),
        };
        Disk::new(super::Drive::Nvme(drive), properties, page)
    }
}

/// Puts the address of a page into a command.
fn with_page(mut command: Command, page: u64) -> Command {
    debug_assert!(page.is_multiple_of(FRAME_SIZE));
    (command[6], command[7]) = (page as u32, (page >> 32) as u32);
    command
}

impl Driver for Drive {
    fn kind(&self) -> &'static str {
        "NVMe"
    }

    fn transfer(
        &mut self,
        sector: u64,
        sectors: u16,
        page: &SharedPage,
        direction: Direction,
    ) -> Result<(), Failure> {
        let mut command = with_page([0; 16], page.address());
        command[0] = match direction {
            Direction::Read => 0x02,
            Direction::Write => 0x01,
        };
        command[1] = self.namespace;
        (command[10], command[11]) = (sector as u32, (sector >> 32) as u32);
        command[12] = u32::from(sectors) - 1;
        self.run(&command)
    }

    fn flush(&mut self) -> Result<(), Failure> {
        let mut command = [0; 16];
        command[1] = self.namespace;
        self.run(&command)
    }
}

impl Drive {
    fn run(&mut self, command: &Command) -> Result<(), Failure> {
        // SAFETY: `open` told the disk about the queue. Commands only have the
        // disk's shared page in them, which is a whole page.
        unsafe { self.queue.run(&self.registers, self.doorbell_size, command) }
    }
}

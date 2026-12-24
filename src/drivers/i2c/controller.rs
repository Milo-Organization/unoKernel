//! The I2C controller by Synopsys, which AMD builds into its processors. Intel
//! does too, but there it is a PCI device and needs to be started first.

use super::Problem;
use crate::cpu::timer;
use crate::process::task;

pub const REGISTERS_SIZE: u64 = 0x100;

// Where the registers are.
pub const CONTROL: u32 = 0x00;
pub const TARGET: u32 = 0x04;
pub const DATA: u32 = 0x10;
const FAST_HIGH_TIME: u32 = 0x1C;
const FAST_LOW_TIME: u32 = 0x20;
const WANTED_INTERRUPTS: u32 = 0x30;
pub const EVENTS: u32 = 0x34;
pub const CLEAR_EVENTS: u32 = 0x40;
pub const CLEAR_FAILURE: u32 = 0x54;
pub const ENABLE: u32 = 0x6C;
pub const STATUS: u32 = 0x70;
const HOLD_TIME: u32 = 0x7C;
pub const FAILURE: u32 = 0x80;
pub const IS_ENABLED: u32 = 0x9C;
pub const FEATURES: u32 = 0xF4;
pub const KIND: u32 = 0xFC;

/// What `KIND` says in every controller of this family.
pub const SYNOPSYS: u32 = 0x4457_0140;

// Parts of `DATA`, next to the byte.
pub const READ: u32 = 1 << 8;
pub const STOP: u32 = 1 << 9;
pub const RESTART: u32 = 1 << 10;

// Events.
pub const FAILED: u32 = 1 << 6;
pub const STOPPED: u32 = 1 << 9;

// Parts of `STATUS`.
pub const HAS_ROOM: u32 = 1 << 1;
pub const HAS_INPUT: u32 = 1 << 3;

/// The registers, and something to do while waiting for them.
pub trait Registers {
    fn read(&mut self, register: u32) -> u32;
    fn write(&mut self, register: u32, value: u32);
    /// The time in milliseconds.
    fn now(&mut self) -> u64;
    fn pause(&mut self);
}

pub struct Real(u64);

impl Real {
    /// # Safety
    /// The registers of a controller must be mapped there, and nobody else may
    /// use them.
    pub const unsafe fn new(address: u64) -> Self {
        Self(address)
    }

    fn at(&self, register: u32) -> *mut u32 {
        (self.0 + u64::from(register)) as *mut u32
    }
}

impl Registers for Real {
    fn read(&mut self, register: u32) -> u32 {
        // SAFETY: `new` has the promise that these are the registers.
        unsafe { self.at(register).read_volatile() }
    }

    fn write(&mut self, register: u32, value: u32) {
        // SAFETY: as above.
        unsafe { self.at(register).write_volatile(value) };
    }

    fn now(&mut self) -> u64 {
        timer::milliseconds()
    }

    fn pause(&mut self) {
        task::give_way();
        core::hint::spin_loop();
    }
}

pub struct Controller<R> {
    pub registers: R,
    /// How many bytes it can keep until someone reads them.
    capacity: usize,
}

impl<R: Registers> Controller<R> {
    pub fn new(mut registers: R) -> Result<Self, Problem> {
        const IS_MASTER: u32 = 1 << 0;
        const IS_FAST: u32 = 2 << 1;
        const CAN_RESTART: u32 = 1 << 5;
        const IS_NO_DEVICE: u32 = 1 << 6;
        // For 400,000 bits per second, with 150 million steps per second.
        const HIGH_TIME: u32 = 132;
        const LOW_TIME: u32 = 239;
        const USUAL_HOLD_TIME: u32 = 45;

        if registers.read(KIND) != SYNOPSYS {
            return Err(Problem::NoController);
        }
        let capacity = (registers.read(FEATURES) >> 8 & 0xFF) as usize + 1;
        let mut controller = Self {
            registers,
            capacity,
        };
        controller.turn_off()?;
        let registers = &mut controller.registers;
        registers.write(WANTED_INTERRUPTS, 0);
        registers.write(CONTROL, IS_MASTER | IS_FAST | CAN_RESTART | IS_NO_DEVICE);
        registers.write(FAST_HIGH_TIME, HIGH_TIME);
        registers.write(FAST_LOW_TIME, LOW_TIME);
        // The firmware knows this one better, because it depends on the wires.
        if registers.read(HOLD_TIME) & 0xFFFF == 0 {
            registers.write(HOLD_TIME, USUAL_HOLD_TIME);
        }
        Ok(controller)
    }

    fn wait_for(&mut self, mut done: impl FnMut(&mut R) -> bool) -> Result<(), Problem> {
        const LONGEST: u64 = 50;
        let end = self.registers.now() + LONGEST;
        while !done(&mut self.registers) {
            if self.registers.now() > end {
                return Err(Problem::TooSlow);
            }
            self.registers.pause();
        }
        Ok(())
    }

    fn turn_off(&mut self) -> Result<(), Problem> {
        self.registers.write(ENABLE, 0);
        self.wait_for(|registers| registers.read(IS_ENABLED) & 1 == 0)
    }

    /// Sends some bytes to a device, and then receives some.
    pub fn transfer(
        &mut self,
        address: u16,
        output: &[u8],
        input: &mut [u8],
    ) -> Result<(), Problem> {
        self.turn_off()?;
        self.registers.write(TARGET, address.into());
        self.registers.read(CLEAR_EVENTS);
        self.registers.write(ENABLE, 1);
        let result = self.exchange(output, input);
        if result.is_err() {
            const ENABLED: u32 = 1 << 0;
            const GIVE_UP: u32 = 1 << 1;
            // Lets go of the wires, so the next one has a chance.
            self.registers.write(ENABLE, ENABLED | GIVE_UP);
            let _ = self.wait_for(|registers| registers.read(ENABLE) & GIVE_UP == 0);
        }
        self.turn_off().and(result)
    }

    fn exchange(&mut self, output: &[u8], input: &mut [u8]) -> Result<(), Problem> {
        /// Enough for more than 2000 bytes.
        const LONGEST: u64 = 100;

        let end = self.registers.now() + LONGEST;
        let total = output.len() + input.len();
        let (mut next, mut received) = (0, 0);
        loop {
            let events = self.registers.read(EVENTS);
            if events & FAILED != 0 {
                let reason = self.registers.read(FAILURE);
                self.registers.read(CLEAR_FAILURE);
                const NOBODY_THERE: u32 = 0b1111;
                return Err(if reason & NOBODY_THERE != 0 {
                    Problem::NoAnswer
                } else {
                    Problem::TooSlow
                });
            }
            while received < input.len() && self.registers.read(STATUS) & HAS_INPUT != 0 {
                input[received] = self.registers.read(DATA) as u8;
                received += 1;
            }
            // Asking for more than there is room for would lose bytes.
            while next < total
                && next.saturating_sub(output.len()) < received + self.capacity
                && self.registers.read(STATUS) & HAS_ROOM != 0
            {
                let mut command = output.get(next).map_or(READ, |&byte| byte.into());
                if next == output.len() && next > 0 {
                    command |= RESTART;
                }
                next += 1;
                if next == total {
                    command |= STOP;
                }
                self.registers.write(DATA, command);
            }
            if next == total && received == input.len() && events & STOPPED != 0 {
                return Ok(());
            }
            if self.registers.now() > end {
                return Err(Problem::TooSlow);
            }
            self.registers.pause();
        }
    }
}

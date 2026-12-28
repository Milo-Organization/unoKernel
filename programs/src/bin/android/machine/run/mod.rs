//! Goes through the instructions of an app.
//!
//! Calls from one method of the app to another stay in the same loop, so they need no
//! stack in here. `calls` has everything about them, `values` the instructions for
//! arrays and constants, and `math` the ones that only work with numbers.

mod calls;
mod math;
mod values;

use super::class::{Class, State};
use super::errors::throw;
use super::object::Object;
use super::threads::{Thread, WANTS_CLEANING};
use super::{Image, Outcome, Thrown};
use crate::package::dex::Code;
use core::cell::Cell;
use core::sync::atomic::Ordering;

/// After this many jumps back and calls, a thread looks whether others want to run.
const TURN: u32 = 20_000;

/// The method that runs now.
struct Run<'a> {
    thread: &'a Thread,
    image: &'static Image,
    code: &'static Code,
    registers: &'a [Cell<u32>],
    /// The instruction that runs, which matters if it fails.
    pc: usize,
    /// How many calls the thread had before this loop.
    first: usize,
    /// What the last call has returned.
    result: u64,
    error: Object,
    turns: u32,
}

impl Run<'_> {
    fn unit(&self, place: usize) -> u32 {
        self.code.units[place].into()
    }

    /// A number in two units.
    fn long_unit(&self, place: usize) -> u32 {
        self.unit(place) | self.unit(place + 1) << 16
    }

    fn get(&self, register: u32) -> u32 {
        self.registers[register as usize].get()
    }

    fn set(&self, register: u32, value: u32) {
        self.registers[register as usize].set(value);
    }

    fn wide(&self, register: u32) -> u64 {
        u64::from(self.get(register)) | u64::from(self.get(register + 1)) << 32
    }

    fn set_wide(&self, register: u32, value: u64) {
        self.set(register, value as u32);
        self.set(register + 1, (value >> 32) as u32);
    }

    /// An object that has to be there.
    fn object(&self, register: u32) -> Outcome<Object> {
        match Object(self.get(register)).some() {
            Some(object) => Ok(object),
            None => self.missing(),
        }
    }

    #[cold]
    fn missing<T>(&self) -> Outcome<T> {
        throw(self.thread, "java/lang/NullPointerException", "")
    }

    fn ready(&self, class: &'static Class) -> Outcome<()> {
        if class.state.get() == State::Ready {
            Ok(())
        } else {
            self.thread.prepare(class)
        }
    }

    /// The place to go to, which is where the running instruction is plus this.
    fn jump(&mut self, distance: i32) -> usize {
        if distance <= 0 {
            self.take_turn();
        }
        self.pc.wrapping_add_signed(distance as isize)
    }

    fn take_turn(&mut self) {
        self.turns += 1;
        if self.turns > TURN || WANTS_CLEANING.load(Ordering::Relaxed) {
            self.turns = 0;
            self.thread.look_around();
        }
    }

    /// Runs until the first call of this loop returns. Fails if an instruction does.
    fn steps(&mut self) -> Outcome {
        let mut pc = self.pc;
        loop {
            self.pc = pc;
            let unit = self.unit(pc);
            // Most instructions have a register in the high byte, or two in its halves.
            let (a, low, high) = (unit >> 8, unit >> 8 & 15, unit >> 12);
            pc += match unit as u8 {
                0x00 => 1,
                0x01 | 0x07 => {
                    self.set(low, self.get(high));
                    1
                }
                0x02 | 0x08 => {
                    self.set(a, self.get(self.unit(pc + 1)));
                    2
                }
                0x03 | 0x09 => {
                    self.set(self.unit(pc + 1), self.get(self.unit(pc + 2)));
                    3
                }
                0x04 => {
                    self.set_wide(low, self.wide(high));
                    1
                }
                0x05 => {
                    self.set_wide(a, self.wide(self.unit(pc + 1)));
                    2
                }
                0x06 => {
                    self.set_wide(self.unit(pc + 1), self.wide(self.unit(pc + 2)));
                    3
                }
                0x0A | 0x0C => {
                    self.set(a, self.result as u32);
                    1
                }
                0x0B => {
                    self.set_wide(a, self.result);
                    1
                }
                0x0D => {
                    self.set(a, self.error.0);
                    1
                }
                kind @ 0x0E..=0x11 => {
                    let value = match kind {
                        0x0E => 0,
                        0x10 => self.wide(a),
                        _ => self.get(a).into(),
                    };
                    match self.leave(value)? {
                        Some(next) => pc = next,
                        None => return Ok(value),
                    }
                    0
                }
                0x12..=0x1C | 0x1F..=0x26 => self.make_value(unit, pc)?,
                0x1D => {
                    let object = self.object(a)?;
                    self.thread.enter(object);
                    1
                }
                0x1E => {
                    let object = self.object(a)?;
                    self.thread.exit(object)?;
                    1
                }
                0x27 => return Err(Thrown(self.object(a)?)),
                0x28 => {
                    pc = self.jump((a as i8).into());
                    0
                }
                0x29 => {
                    pc = self.jump((self.unit(pc + 1) as i16).into());
                    0
                }
                0x2A => {
                    pc = self.jump(self.long_unit(pc + 1) as i32);
                    0
                }
                0x2B | 0x2C => {
                    let distance = self.choose(self.get(a) as i32, self.long_unit(pc + 1));
                    pc = self.jump(distance);
                    0
                }
                kind @ 0x32..=0x37 => {
                    let (one, two) = (self.get(low) as i32, self.get(high) as i32);
                    if holds(kind - 0x32, one, two) {
                        pc = self.jump((self.unit(pc + 1) as i16).into());
                        0
                    } else {
                        2
                    }
                }
                kind @ 0x38..=0x3D => {
                    if holds(kind - 0x38, self.get(a) as i32, 0) {
                        pc = self.jump((self.unit(pc + 1) as i16).into());
                        0
                    } else {
                        2
                    }
                }
                0x44..=0x51 => self.use_array(unit, pc)?,
                0x52..=0x6D => self.use_field(unit, pc)?,
                0x6E..=0x72 | 0x74..=0x78 => {
                    self.take_turn();
                    match self.call_method(unit, pc)? {
                        Some(start) => {
                            pc = start;
                            0
                        }
                        None => 3,
                    }
                }
                0x2D..=0x31 | 0x7B..=0xE2 => self.calculate(unit, pc)?,
                _ => {
                    let message = "the code has an instruction that does not work here";
                    return throw(self.thread, "java/lang/VerifyError", message);
                }
            };
        }
    }

    /// Where a switch goes for a value.
    fn choose(&self, value: i32, table: u32) -> i32 {
        const IN_A_ROW: u32 = 0x0100;
        let table = self.pc.wrapping_add_signed(table as i32 as isize);
        let count = self.unit(table + 1) as usize;
        let number = |place: usize| self.long_unit(place) as i32;
        let place = if self.unit(table) == IN_A_ROW {
            let place = i64::from(value) - i64::from(number(table + 2));
            usize::try_from(place)
                .ok()
                .filter(|&place| place < count)
                .map(|place| table + 4 + place * 2)
        } else {
            let (mut low, mut high) = (0, count);
            while low < high {
                let middle = usize::midpoint(low, high);
                if number(table + 2 + middle * 2) < value {
                    low = middle + 1;
                } else {
                    high = middle;
                }
            }
            let is_there = low < count && number(table + 2 + low * 2) == value;
            is_there.then(|| table + 2 + (count + low) * 2)
        };
        // It goes on behind the instruction if nothing fits.
        place.map_or(3, number)
    }
}

/// The six comparisons that jumps have.
fn holds(kind: u8, one: i32, two: i32) -> bool {
    match kind {
        0 => one == two,
        1 => one != two,
        2 => one < two,
        3 => one >= two,
        4 => one > two,
        _ => one <= two,
    }
}

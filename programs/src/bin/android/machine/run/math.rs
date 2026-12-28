//! Instructions that calculate, compare and convert numbers.

use super::Run;
use crate::machine::Outcome;
use crate::machine::errors::throw;
use core::cmp::Ordering;

impl Run<'_> {
    /// Returns how long the instruction is.
    pub(super) fn calculate(&mut self, unit: u32, pc: usize) -> Outcome<usize> {
        let kind = unit as u8;
        let (a, low, high) = (unit >> 8, unit >> 8 & 15, unit >> 12);
        match kind {
            0x2D..=0x31 => {
                let list = self.unit(pc + 1);
                self.set(a, self.compare(kind, list & 0xFF, list >> 8) as u32);
                Ok(2)
            }
            0x7B..=0x8F => {
                self.convert(kind, low, high);
                Ok(1)
            }
            0x90..=0xAF => {
                let list = self.unit(pc + 1);
                self.combine(kind - 0x90, a, list & 0xFF, list >> 8)?;
                Ok(2)
            }
            0xB0..=0xCF => {
                self.combine(kind - 0xB0, low, low, high)?;
                Ok(1)
            }
            0xD0..=0xD7 => {
                let number = self.unit(pc + 1) as i16;
                let value = self.whole(kind - 0xD0, true, self.get(high) as i32, number.into())?;
                self.set(low, value as u32);
                Ok(2)
            }
            _ => {
                let list = self.unit(pc + 1);
                let number = (list >> 8) as i8;
                let one = self.get(list & 0xFF) as i32;
                let value = self.whole(kind - 0xD8, true, one, number.into())?;
                self.set(a, value as u32);
                Ok(2)
            }
        }
    }

    fn compare(&self, kind: u8, one: u32, two: u32) -> i32 {
        let float = |register| f32::from_bits(self.get(register));
        let double = |register| f64::from_bits(self.wide(register));
        let order = match kind {
            0x31 => Some((self.wide(one) as i64).cmp(&(self.wide(two) as i64))),
            0x2D | 0x2E => float(one).partial_cmp(&float(two)),
            _ => double(one).partial_cmp(&double(two)),
        };
        match order {
            Some(Ordering::Less) => -1,
            Some(Ordering::Equal) => 0,
            Some(Ordering::Greater) => 1,
            // The two forms are for this case, where one of them is no number.
            None if matches!(kind, 0x2D | 0x2F) => -1,
            None => 1,
        }
    }

    fn convert(&self, kind: u8, to: u32, from: u32) {
        let int = || self.get(from) as i32;
        let long = || self.wide(from) as i64;
        let float = || f32::from_bits(self.get(from));
        let double = || f64::from_bits(self.wide(from));
        let set_float = |value: f32| self.set(to, value.to_bits());
        let set_double = |value: f64| self.set_wide(to, value.to_bits());
        match kind {
            0x7B => self.set(to, int().wrapping_neg() as u32),
            0x7C => self.set(to, !self.get(from)),
            0x7D => self.set_wide(to, long().wrapping_neg() as u64),
            0x7E => self.set_wide(to, !self.wide(from)),
            0x7F => set_float(-float()),
            0x80 => set_double(-double()),
            0x81 => self.set_wide(to, i64::from(int()) as u64),
            0x82 => set_float(int() as f32),
            0x83 => set_double(int().into()),
            0x84 => self.set(to, self.get(from)),
            0x85 => set_float(long() as f32),
            0x86 => set_double(long() as f64),
            0x87 => self.set(to, float() as i32 as u32),
            0x88 => self.set_wide(to, float() as i64 as u64),
            0x89 => set_double(float().into()),
            0x8A => self.set(to, double() as i32 as u32),
            0x8B => self.set_wide(to, double() as i64 as u64),
            0x8C => set_float(double() as f32),
            0x8D => self.set(to, int() as i8 as i32 as u32),
            0x8E => self.set(to, self.get(from) & 0xFFFF),
            _ => self.set(to, int() as i16 as i32 as u32),
        }
    }

    /// Two numbers of the same type: whole ones, long ones, and two sizes with a point.
    fn combine(&self, kind: u8, to: u32, one: u32, two: u32) -> Outcome<()> {
        match kind {
            0..11 => {
                let (one, two) = (self.get(one) as i32, self.get(two) as i32);
                self.set(to, self.whole(kind, false, one, two)? as u32);
            }
            11..22 => {
                let one = self.wide(one) as i64;
                // How far to shift is no long number.
                let value = if kind >= 19 {
                    let two = self.get(two);
                    match kind {
                        19 => one.wrapping_shl(two),
                        20 => one.wrapping_shr(two),
                        _ => (one as u64).wrapping_shr(two) as i64,
                    }
                } else {
                    let two = self.wide(two) as i64;
                    match kind - 11 {
                        0 => one.wrapping_add(two),
                        1 => one.wrapping_sub(two),
                        2 => one.wrapping_mul(two),
                        3 | 4 if two == 0 => return self.by_zero(),
                        3 => one.wrapping_div(two),
                        4 => one.wrapping_rem(two),
                        5 => one & two,
                        6 => one | two,
                        _ => one ^ two,
                    }
                };
                self.set_wide(to, value as u64);
            }
            22..27 => {
                let (one, two) = (f32::from_bits(self.get(one)), f32::from_bits(self.get(two)));
                let value = match kind - 22 {
                    0 => one + two,
                    1 => one - two,
                    2 => one * two,
                    3 => one / two,
                    _ => one % two,
                };
                self.set(to, value.to_bits());
            }
            _ => {
                let (one, two) = (
                    f64::from_bits(self.wide(one)),
                    f64::from_bits(self.wide(two)),
                );
                let value = match kind - 27 {
                    0 => one + two,
                    1 => one - two,
                    2 => one * two,
                    3 => one / two,
                    _ => one % two,
                };
                self.set_wide(to, value.to_bits());
            }
        }
        Ok(())
    }

    #[cold]
    fn by_zero<T>(&self) -> Outcome<T> {
        throw(
            self.thread,
            "java/lang/ArithmeticException",
            "divide by zero",
        )
    }

    /// With a number from the code, subtracting works the other way around.
    fn whole(&self, kind: u8, is_turned: bool, one: i32, two: i32) -> Outcome<i32> {
        Ok(match kind {
            0 => one.wrapping_add(two),
            1 if is_turned => two.wrapping_sub(one),
            1 => one.wrapping_sub(two),
            2 => one.wrapping_mul(two),
            3 | 4 if two == 0 => return self.by_zero(),
            3 => one.wrapping_div(two),
            4 => one.wrapping_rem(two),
            5 => one & two,
            6 => one | two,
            7 => one ^ two,
            8 => one.wrapping_shl(two as u32),
            9 => one.wrapping_shr(two as u32),
            _ => (one as u32).wrapping_shr(two as u32) as i32,
        })
    }
}

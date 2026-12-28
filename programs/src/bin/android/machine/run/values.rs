//! Instructions for constants, new objects, arrays and fields.

use super::Run;
use crate::machine::Outcome;
use crate::machine::class::{Class, Field, Kind, flags};
use crate::machine::errors::throw;
use crate::machine::object::{Object, Plain};
use alloc::format;
use core::cell::Cell;

impl Run<'_> {
    /// Constants, and what makes or looks at objects. Returns how long the instruction is.
    pub(super) fn make_value(&mut self, unit: u32, pc: usize) -> Outcome<usize> {
        let (a, low, high) = (unit >> 8, unit >> 8 & 15, unit >> 12);
        let next = |run: &Self| run.unit(pc + 1);
        Ok(match unit as u8 {
            0x12 => {
                self.set(low, ((unit as i16) >> 12) as i32 as u32);
                1
            }
            0x13 => {
                self.set(a, next(self) as i16 as i32 as u32);
                2
            }
            0x14 => {
                self.set(a, self.long_unit(pc + 1));
                3
            }
            0x15 => {
                self.set(a, next(self) << 16);
                2
            }
            0x16 => {
                self.set_wide(a, next(self) as i16 as i64 as u64);
                2
            }
            0x17 => {
                self.set_wide(a, self.long_unit(pc + 1) as i32 as i64 as u64);
                3
            }
            0x18 => {
                let (low, high) = (self.long_unit(pc + 1), self.long_unit(pc + 3));
                self.set_wide(a, u64::from(low) | u64::from(high) << 32);
                5
            }
            0x19 => {
                self.set_wide(a, u64::from(next(self)) << 48);
                2
            }
            0x1A => {
                self.set(a, self.image.text(self.thread, next(self))?.0);
                2
            }
            0x1B => {
                let text = self.long_unit(pc + 1);
                self.set(a, self.image.text(self.thread, text)?.0);
                3
            }
            0x1C => {
                let class = self.class(next(self))?;
                self.set(a, self.thread.class_object(class)?.0);
                2
            }
            0x1F => {
                if let Some(object) = Object(self.get(a)).some() {
                    let class = self.class(next(self))?;
                    if !object.class().is_a(class) {
                        return self.wrong_class(object, class);
                    }
                }
                2
            }
            0x20 => {
                let is_it = match Object(self.get(high)).some() {
                    Some(object) => object.class().is_a(self.class(next(self))?),
                    None => false,
                };
                self.set(low, is_it.into());
                2
            }
            0x21 => {
                self.set(low, self.array(high)?.length() as u32);
                1
            }
            0x22 => {
                let class = self.class(next(self))?;
                if class.flags & flags::ABSTRACT != 0 {
                    let name = class.full_name();
                    return throw(self.thread, "java/lang/InstantiationError", &name);
                }
                self.ready(class)?;
                self.set(a, self.thread.new_object(class)?.0);
                2
            }
            0x23 => {
                let class = self.class(next(self))?;
                let array = self.new_array(class, self.get(high) as i32)?;
                self.set(low, array.0);
                2
            }
            kind @ (0x24 | 0x25) => {
                let count = if kind == 0x25 { a } else { high };
                let class = self.class(next(self))?;
                let array = self.new_array(class, count as i32)?;
                if class.item_size() != 4 {
                    return throw(self.thread, "java/lang/VerifyError", class.name);
                }
                let list = self.unit(pc + 2);
                for (place, item) in array.items::<u32>().iter().enumerate() {
                    let place = place as u32;
                    let register = match kind {
                        0x25 => list + place,
                        _ if place == 4 => low,
                        _ => list >> (place * 4) & 15,
                    };
                    item.set(self.get(register));
                }
                self.result = array.0.into();
                3
            }
            _ => {
                self.fill_array(self.array(a)?, self.long_unit(pc + 1))?;
                3
            }
        })
    }

    fn class(&self, number: u32) -> Outcome<&'static Class> {
        self.image.class(self.thread, number)
    }

    #[cold]
    fn wrong_class<T>(&self, object: Object, class: &Class) -> Outcome<T> {
        let message = format!("{} is no {}", object.class().full_name(), class.full_name());
        throw(self.thread, "java/lang/ClassCastException", &message)
    }

    fn new_array(&self, class: &'static Class, length: i32) -> Outcome<Object> {
        if !matches!(class.kind, Kind::Array(_)) {
            return throw(self.thread, "java/lang/VerifyError", class.name);
        }
        match usize::try_from(length) {
            Ok(length) => {
                let size = length.saturating_mul(class.item_size());
                self.thread.make_room(size);
                self.thread.make_array(class, length)
            }
            Err(_) => {
                let message = format!("{length}");
                throw(
                    self.thread,
                    "java/lang/NegativeArraySizeException",
                    &message,
                )
            }
        }
    }

    fn array(&self, register: u32) -> Outcome<Object> {
        let array = self.object(register)?;
        if matches!(array.class().kind, Kind::Array(_)) {
            Ok(array)
        } else {
            throw(self.thread, "java/lang/VerifyError", "this is no array")
        }
    }

    /// Copies numbers from the code to a new array.
    fn fill_array(&self, array: Object, table: u32) -> Outcome<()> {
        let table = self.pc.wrapping_add_signed(table as i32 as isize);
        let (size, count) = (
            self.unit(table + 1) as usize,
            self.long_unit(table + 2) as usize,
        );
        if size != array.class().item_size() || count > array.length() {
            return self.outside(count as i32, array.length());
        }
        let units = &self.code.units[table + 4..][..(size * count).div_ceil(2)];
        let unit = |place: usize| u64::from(units[place]);
        match size {
            1 => {
                for (place, item) in array.items::<u8>()[..count].iter().enumerate() {
                    item.set((units[place / 2] >> (place % 2 * 8)) as u8);
                }
            }
            2 => {
                let items = array.items::<u16>().iter();
                items.zip(units).for_each(|(item, &unit)| item.set(unit));
            }
            4 => {
                for (place, item) in array.items::<u32>()[..count].iter().enumerate() {
                    item.set((unit(place * 2) | unit(place * 2 + 1) << 16) as u32);
                }
            }
            _ => {
                for (place, item) in array.items::<u64>()[..count].iter().enumerate() {
                    let parts = (0..4).map(|part| unit(place * 4 + part) << (part * 16));
                    item.set(parts.sum());
                }
            }
        }
        Ok(())
    }

    #[cold]
    fn outside<T>(&self, place: i32, length: usize) -> Outcome<T> {
        let message = format!("length={length}; index={place}");
        throw(
            self.thread,
            "java/lang/ArrayIndexOutOfBoundsException",
            &message,
        )
    }

    /// Reads or writes an item of an array.
    pub(super) fn use_array(&mut self, unit: u32, pc: usize) -> Outcome<usize> {
        let (value, list) = (unit >> 8, self.unit(pc + 1));
        let array = self.array(list & 0xFF)?;
        let place = self.get(list >> 8) as i32;
        let kind = unit as u8;
        // The instruction has to fit what is in the array.
        let size = match (kind - 0x44) % 7 {
            0 | 2 => 4,
            1 => 8,
            3 | 4 => 1,
            _ => 2,
        };
        if place as u32 as usize >= array.length() {
            return self.outside(place, array.length());
        }
        if array.class().item_size() != size {
            return throw(
                self.thread,
                "java/lang/VerifyError",
                "the array has other items",
            );
        }
        fn item<T: Plain>(array: Object, place: i32) -> &'static Cell<T> {
            &array.items()[place as usize]
        }
        match kind {
            0x44 | 0x46 => self.set(value, item(array, place).get()),
            0x45 => self.set_wide(value, item(array, place).get()),
            0x47 | 0x48 => self.set(value, item::<i8>(array, place).get() as i32 as u32),
            0x49 => self.set(value, item::<u16>(array, place).get().into()),
            0x4A => self.set(value, item::<i16>(array, place).get() as i32 as u32),
            0x4B => item(array, place).set(self.get(value)),
            0x4C => item(array, place).set(self.wide(value)),
            0x4D => {
                let object = Object(self.get(value));
                if let Kind::Array(wanted) = array.class().kind
                    && !object.is_null()
                    && !object.class().is_a(wanted)
                {
                    let name = object.class().full_name();
                    return throw(self.thread, "java/lang/ArrayStoreException", &name);
                }
                item(array, place).set(object);
            }
            0x4E | 0x4F => item(array, place).set(self.get(value) as u8),
            _ => item(array, place).set(self.get(value) as u16),
        }
        Ok(2)
    }

    /// Reads or writes a field.
    pub(super) fn use_field(&mut self, unit: u32, pc: usize) -> Outcome<usize> {
        const STATIC: u8 = 0x60;
        let kind = unit as u8;
        let field = self.image.field(self.thread, self.unit(pc + 1))?;
        if field.is_static() != (kind >= STATIC) {
            return throw(
                self.thread,
                "java/lang/IncompatibleClassChangeError",
                field.name,
            );
        }
        if kind >= STATIC {
            self.ready(field.class())?;
            let value = &field.value;
            let register = unit >> 8;
            match kind {
                0x61 => self.set_wide(register, value.get()),
                0x60..=0x66 => self.set(register, value.get() as u32),
                0x68 => value.set(self.wide(register)),
                _ => value.set(self.get(register).into()),
            }
            return Ok(2);
        }
        let register = unit >> 8 & 15;
        let object = Object(self.get(unit >> 12));
        if object.is_null() {
            return self.no_object(field);
        }
        let place = field.offset;
        match (field.kind.as_bytes()[0], kind < 0x59) {
            (b'J' | b'D', true) => self.set_wide(register, object.get(place)),
            (b'J' | b'D', false) => object.set(place, self.wide(register)),
            (b'Z' | b'B', true) => self.set(register, object.get::<i8>(place) as i32 as u32),
            (b'Z' | b'B', false) => object.set(place, self.get(register) as u8),
            (b'C', true) => self.set(register, object.get::<u16>(place).into()),
            (b'S', true) => self.set(register, object.get::<i16>(place) as i32 as u32),
            (b'C' | b'S', false) => object.set(place, self.get(register) as u16),
            (_, true) => self.set(register, object.get(place)),
            (_, false) => object.set(place, self.get(register)),
        }
        Ok(2)
    }

    #[cold]
    fn no_object<T>(&self, field: &Field) -> Outcome<T> {
        let message = format!("the field {} of nothing", field.name);
        throw(self.thread, "java/lang/NullPointerException", &message)
    }
}

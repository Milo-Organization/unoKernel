//! How values turn into other kinds of values.

use super::heap::Value;
use super::names::Kind;
use super::{Hardware, Machine, Problem};
use core::cmp::Ordering;

/// Enough for a number in any form.
struct Digits {
    text: [u8; 20],
    length: usize,
}

fn digits(mut number: u64, base: u64, least: usize) -> Digits {
    let mut digits = Digits {
        text: [b'0'; 20],
        length: 0,
    };
    while number > 0 || digits.length < least.max(1) {
        let digit = (number % base) as u8;
        digits.text[digits.length] = if digit < 10 {
            b'0' + digit
        } else {
            b'A' + digit - 10
        };
        digits.length += 1;
        number /= base;
    }
    digits.text[..digits.length].reverse();
    digits
}

impl<H: Hardware> Machine<'_, H> {
    /// Leaves out what does not fit into the numbers of old code.
    pub(super) fn trim(&self, number: u64) -> u64 {
        if self.has_long_numbers {
            number
        } else {
            number & u64::from(u32::MAX)
        }
    }

    pub(super) fn number_size(&self) -> usize {
        if self.has_long_numbers { 8 } else { 4 }
    }

    /// Follows references until there is a real value. Devices and such stay as
    /// they are.
    pub(super) fn settle(&mut self, mut value: Value) -> Result<Value, Problem> {
        // More than this can only be a circle.
        for _ in 0..8 {
            value = match value {
                Value::Slot(place) => self.slots[place as usize],
                Value::Element(block, place) => self.element(block, place)?,
                Value::Path(at, scope) => Value::Node(self.resolve_path(at, scope)?),
                Value::Node(id) => match self.names.kind(id)? {
                    Kind::Value(_) | Kind::Field { .. } | Kind::BufferField { .. } => {
                        self.read_node(id)?
                    }
                    _ => return Ok(value),
                },
                _ => return Ok(value),
            };
        }
        Err(Problem::TooDeep)
    }

    /// One part of a package, or one byte of something else.
    fn element(&self, block: u32, place: u32) -> Result<Value, Problem> {
        let place = place as usize;
        if self.heap.is_package(block) {
            return self.heap.element(block, place).ok_or(Problem::NotFound);
        }
        Ok(Value::Integer(self.heap.byte(block, place).into()))
    }

    pub(super) fn as_integer(&mut self, value: Value) -> Result<u64, Problem> {
        let number = match self.settle(value)? {
            Value::Nothing => 0,
            Value::Integer(number) => number,
            Value::Buffer(block) => (0..self.number_size()).fold(0, |number, place| {
                number | u64::from(self.heap.byte(block, place)) << (place * 8)
            }),
            Value::Text(block) => self.parse(block, 16),
            _ => return Err(Problem::WrongType),
        };
        Ok(self.trim(number))
    }

    /// Reads the digits at the start of a text.
    pub(super) fn parse(&self, block: u32, base: u32) -> u64 {
        let mut text = self
            .heap
            .bytes(block)
            .skip_while(|&byte| byte == b' ')
            .peekable();
        let mut number = 0u64;
        let mut base = base;
        let mut is_first = true;
        while let Some(byte) = text.next() {
            if is_first && byte == b'0' && matches!(text.peek(), Some(b'x' | b'X')) {
                base = 16;
                text.next();
                continue;
            }
            is_first = false;
            let Some(digit) = char::from(byte).to_digit(base) else {
                break;
            };
            number = number.wrapping_mul(base.into()).wrapping_add(digit.into());
        }
        number
    }

    /// Numbers get the bytes that they have in memory.
    pub(super) fn as_buffer(&mut self, value: Value) -> Result<Value, Problem> {
        let block = match self.settle(value)? {
            Value::Buffer(block) => block,
            Value::Text(old) => {
                // With the zero at the end that texts have in the tables.
                let length = self.heap.length(old);
                let new = self.heap.new_bytes(length + 1)?;
                for place in 0..length {
                    let byte = self.heap.byte(old, place);
                    self.heap.set_byte(new, place, byte);
                }
                new
            }
            Value::Integer(number) => {
                let size = self.number_size();
                self.heap
                    .add_bytes(number.to_le_bytes()[..size].iter().copied())?
            }
            _ => return Err(Problem::WrongType),
        };
        Ok(Value::Buffer(block))
    }

    /// `base` is for numbers. Short ones get zeros in front if `is_full`.
    pub(super) fn as_text(
        &mut self,
        value: Value,
        base: u64,
        is_full: bool,
    ) -> Result<Value, Problem> {
        let block = match self.settle(value)? {
            Value::Text(block) => block,
            Value::Integer(number) => {
                let least = if is_full { self.number_size() * 2 } else { 1 };
                let digits = digits(number, base, least);
                self.heap
                    .add_bytes(digits.text[..digits.length].iter().copied())?
            }
            Value::Buffer(old) => {
                // Bytes with a comma in between.
                let width = if base == 16 { 4 } else { 3 };
                let count = self.heap.length(old);
                let length = (count * (width + 1)).saturating_sub(1);
                let new = self.heap.new_bytes(length)?;
                for place in 0..count {
                    let number = self.heap.byte(old, place).into();
                    let start = place * (width + 1);
                    let digits = digits(number, base, if base == 16 { 2 } else { 3 });
                    if base == 16 {
                        self.heap.set_byte(new, start, b'0');
                        self.heap.set_byte(new, start + 1, b'x');
                    }
                    for (i, digit) in digits.text[..digits.length].iter().enumerate() {
                        let first = start + width - digits.length;
                        self.heap.set_byte(new, first + i, *digit);
                    }
                    self.heap.set_byte(new, start + width, b',');
                }
                new
            }
            _ => return Err(Problem::WrongType),
        };
        Ok(Value::Text(block))
    }

    /// Turns a value into the kind that another one has.
    pub(super) fn convert(&mut self, value: Value, like: Value) -> Result<Value, Problem> {
        match like {
            Value::Integer(_) => self.as_integer(value).map(Value::Integer),
            Value::Text(_) => self.as_text(value, 16, true),
            Value::Buffer(_) => self.as_buffer(value),
            _ => Err(Problem::WrongType),
        }
    }

    pub(super) fn compare(&mut self, first: Value, second: Value) -> Result<Ordering, Problem> {
        let first = match self.settle(first)? {
            Value::Nothing => Value::Integer(0),
            first => first,
        };
        let second = self.convert(second, first)?;
        match (first, second) {
            (Value::Integer(first), Value::Integer(second)) => Ok(first.cmp(&second)),
            (Value::Text(first), Value::Text(second))
            | (Value::Buffer(first), Value::Buffer(second)) => {
                Ok(self.heap.bytes(first).cmp(self.heap.bytes(second)))
            }
            _ => Err(Problem::WrongType),
        }
    }

    /// Puts the second value behind the first one.
    pub(super) fn join(&mut self, first: Value, second: Value) -> Result<Value, Problem> {
        let first = self.settle(first)?;
        let second = self.convert(second, first)?;
        let first = match first {
            // Two numbers become a buffer.
            Value::Integer(_) => self.as_buffer(first)?,
            _ => first,
        };
        let second = match second {
            Value::Integer(_) => self.as_buffer(second)?,
            _ => second,
        };
        let (Value::Text(a) | Value::Buffer(a), Value::Text(b) | Value::Buffer(b)) =
            (first, second)
        else {
            return Err(Problem::WrongType);
        };
        let new = self.join_parts([(a, 0, self.heap.length(a)), (b, 0, self.heap.length(b))])?;
        Ok(match first {
            Value::Text(_) => Value::Text(new),
            _ => Value::Buffer(new),
        })
    }

    /// Copies parts of blocks into a new one. Each has a start and a length.
    pub(super) fn join_parts<const N: usize>(
        &mut self,
        parts: [(u32, usize, usize); N],
    ) -> Result<u32, Problem> {
        let length = parts.iter().map(|part| part.2).sum();
        let new = self.heap.new_bytes(length)?;
        let mut to = 0;
        for (block, start, length) in parts {
            for place in start..start + length {
                let byte = self.heap.byte(block, place);
                self.heap.set_byte(new, to, byte);
                to += 1;
            }
        }
        Ok(new)
    }
}

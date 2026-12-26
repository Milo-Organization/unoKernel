//! Works out values: numbers, texts, and what gets done with them.

use super::{Cursor, Frame, code, extended, starts_name};
use crate::power::aml::heap::Value;
use crate::power::aml::names::{Kind, NodeId};
use crate::power::aml::{Hardware, Machine, Problem, SLOTS_PER_METHOD};
use core::cmp::Ordering;

impl<H: Hardware> Machine<'_, H> {
    pub(super) fn integer(&mut self, c: &mut Cursor, frame: &Frame) -> Result<u64, Problem> {
        let value = self.term(c, frame)?;
        self.as_integer(value)
    }

    /// Where a result goes, as a reference.
    pub(super) fn target(&mut self, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
        let first = self.peek(c)?;
        if starts_name(first) {
            let path = self.path(c)?;
            return self.resolve(&path, frame.scope).map(Value::Node);
        }
        c.at += 1;
        let slot = |place: u8| Value::Slot((frame.slots + usize::from(place)) as u32);
        match first {
            code::ZERO => Ok(Value::Nothing),
            code::VARIABLE..=0x67 => Ok(slot(first - code::VARIABLE)),
            code::ARGUMENT..=0x6E => Ok(slot(8 + first - code::ARGUMENT)),
            code::EXTENDED if self.peek(c)? == extended::DEBUG => {
                c.at += 1;
                Ok(Value::Nothing)
            }
            // The result of these is a reference already.
            code::FOLLOW => self.term(c, frame),
            code::INDEX | code::REFERENCE => {
                c.at -= 1;
                self.term(c, frame)
            }
            _ => Err(Problem::Unsupported(first)),
        }
    }

    pub(super) fn store(
        &mut self,
        target: Value,
        value: Value,
        is_exact: bool,
    ) -> Result<(), Problem> {
        match target {
            Value::Nothing => Ok(()),
            Value::Slot(place) => {
                let place = place as usize;
                let old = self.slots[place];
                // An argument can stand for something else that should change.
                let is_argument = place % SLOTS_PER_METHOD >= 8;
                if is_argument && !is_exact {
                    match old {
                        Value::Element(..) => return self.store(old, value, false),
                        Value::Node(id) if self.is_data(id) => {
                            return self.write_node(id, value, false);
                        }
                        _ => {}
                    }
                }
                self.slots[place] = self.heap.copy(value, 8)?;
                Ok(())
            }
            Value::Node(id) => self.write_node(id, value, is_exact),
            Value::Element(block, place) if self.heap.is_package(block) => {
                let value = self.heap.copy(value, 8)?;
                self.heap.set_element(block, place as usize, value);
                Ok(())
            }
            Value::Element(block, place) => {
                let byte = self.as_integer(value)? as u8;
                self.heap.set_byte(block, place as usize, byte);
                Ok(())
            }
            _ => Err(Problem::WrongType),
        }
    }

    pub(super) fn is_data(&self, id: NodeId) -> bool {
        matches!(
            self.kind(id),
            Kind::Value(_) | Kind::Field { .. } | Kind::BufferField { .. }
        )
    }

    /// Stores a result, and passes it on.
    pub(super) fn finish(
        &mut self,
        c: &mut Cursor,
        frame: &Frame,
        value: Value,
    ) -> Result<Value, Problem> {
        if self.peek(c)? == code::ZERO {
            c.at += 1;
            return Ok(value);
        }
        let target = self.target(c, frame)?;
        self.store(target, value, false)?;
        Ok(value)
    }

    pub(super) fn truth(&self, is_true: bool) -> Value {
        Value::Integer(if is_true { self.trim(u64::MAX) } else { 0 })
    }

    pub(super) fn term(&mut self, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
        self.check()?;
        let first = self.peek(c)?;
        if starts_name(first) {
            return self.named(c, frame);
        }
        c.at += 1;
        let slot = |place: u8| frame.slots + usize::from(place);
        Ok(match first {
            code::ZERO => Value::Integer(0),
            code::ONE => Value::Integer(1),
            code::ONES => Value::Integer(self.trim(u64::MAX)),
            code::BYTE => Value::Integer(self.number(c, 1)?),
            code::WORD => Value::Integer(self.number(c, 2)?),
            code::DOUBLE => Value::Integer(self.number(c, 4)?),
            code::QUAD => {
                let number = self.number(c, 8)?;
                Value::Integer(self.trim(number))
            }
            code::TEXT | code::BUFFER | code::PACKAGE | code::LONG_PACKAGE => {
                return self.literal(first, c, frame);
            }
            code::VARIABLE..=0x67 => self.slots[slot(first - code::VARIABLE)],
            code::ARGUMENT..=0x6E => self.slots[slot(8 + first - code::ARGUMENT)],
            code::ADD | code::SUBTRACT | code::MULTIPLY..=code::EXCLUSIVE_OR | code::REMAINDER => {
                return self.calculate(first, c, frame);
            }
            code::BOTH..=code::LESS => return self.decide(first, c, frame),
            code::JOIN
            | code::JOIN_RESOURCES
            | code::TO_BUFFER..=code::TO_INTEGER
            | code::TO_TEXT
            | code::MIDDLE => return self.transform(first, c, frame),
            code::EXTENDED => return self.extended(c, frame),
            _ => return self.other(first, c, frame),
        })
    }

    #[inline(never)]
    pub(super) fn literal(
        &mut self,
        kind: u8,
        c: &mut Cursor,
        frame: &Frame,
    ) -> Result<Value, Problem> {
        if kind == code::TEXT {
            let rest = self.code.get(c.at..).ok_or(Problem::Damaged)?;
            let length = rest.iter().position(|&byte| byte == 0);
            let length = length.ok_or(Problem::Damaged)?;
            c.at += length + 1;
            let block = self.heap.add_bytes(rest[..length].iter().copied())?;
            return Ok(Value::Text(block));
        }
        let mut inside = self.package(c)?;
        if kind == code::BUFFER {
            let size = self.integer(&mut inside, frame)?;
            let data = self.code.get(inside.at..inside.end);
            let data = data.ok_or(Problem::Damaged)?;
            let size = usize::try_from(size).map_err(|_| Problem::NoMemory)?;
            let block = self.heap.new_bytes(size.max(data.len()))?;
            for (place, &byte) in data.iter().enumerate() {
                self.heap.set_byte(block, place, byte);
            }
            return Ok(Value::Buffer(block));
        }
        let count = if kind == code::PACKAGE {
            self.byte(&mut inside)?.into()
        } else {
            self.integer(&mut inside, frame)?
        };
        let count = usize::try_from(count).map_err(|_| Problem::NoMemory)?;
        let block = self.heap.new_package(count)?;
        let mut place = 0;
        while inside.at < inside.end && place < count {
            let value = if starts_name(self.peek(&inside)?) {
                // It may lead to something that only comes later.
                let at = inside.at as u32;
                self.path(&mut inside)?;
                Value::Path(at, frame.scope)
            } else {
                self.term(&mut inside, frame)?
            };
            self.heap.set_element(block, place, value);
            place += 1;
        }
        Ok(Value::Package(block))
    }

    #[inline(never)]
    pub(super) fn calculate(
        &mut self,
        kind: u8,
        c: &mut Cursor,
        frame: &Frame,
    ) -> Result<Value, Problem> {
        let first = self.integer(c, frame)?;
        if matches!(kind, code::NOT_AND | code::NOT_OR) {
            let second = self.integer(c, frame)?;
            let result = match kind {
                code::NOT_AND => !(first & second),
                _ => !(first | second),
            };
            return self.finish(c, frame, Value::Integer(self.trim(result)));
        }
        let second = self.integer(c, frame)?;
        // Whatever moves out is gone, even if it is everything.
        let shift = |result: Option<u64>| result.unwrap_or(0);
        let distance = second.min(64) as u32;
        let result = match kind {
            code::ADD => first.wrapping_add(second),
            code::SUBTRACT => first.wrapping_sub(second),
            code::MULTIPLY => first.wrapping_mul(second),
            code::SHIFT_LEFT => shift(first.checked_shl(distance)),
            code::SHIFT_RIGHT => shift(first.checked_shr(distance)),
            code::AND => first & second,
            code::OR => first | second,
            code::EXCLUSIVE_OR => first ^ second,
            code::REMAINDER => first.checked_rem(second).ok_or(Problem::DivisionByZero)?,
            code::DIVIDE => {
                let rest = first.checked_rem(second).ok_or(Problem::DivisionByZero)?;
                self.finish(c, frame, Value::Integer(rest))?;
                first / second
            }
            _ => return Err(Problem::Unsupported(kind)),
        };
        self.finish(c, frame, Value::Integer(self.trim(result)))
    }

    #[inline(never)]
    pub(super) fn decide(
        &mut self,
        kind: u8,
        c: &mut Cursor,
        frame: &Frame,
    ) -> Result<Value, Problem> {
        let result = match kind {
            code::IS_ZERO => self.integer(c, frame)? == 0,
            code::BOTH | code::EITHER => {
                // Both sides always run.
                let first = self.integer(c, frame)? != 0;
                let second = self.integer(c, frame)? != 0;
                if kind == code::BOTH {
                    first && second
                } else {
                    first || second
                }
            }
            _ => {
                let first = self.term(c, frame)?;
                let second = self.term(c, frame)?;
                let wanted = match kind {
                    code::EQUAL => Ordering::Equal,
                    code::GREATER => Ordering::Greater,
                    _ => Ordering::Less,
                };
                self.compare(first, second)? == wanted
            }
        };
        Ok(self.truth(result))
    }

    #[inline(never)]
    pub(super) fn transform(
        &mut self,
        kind: u8,
        c: &mut Cursor,
        frame: &Frame,
    ) -> Result<Value, Problem> {
        let value = self.term(c, frame)?;
        let value = self.settle(value)?;
        let result = match kind {
            code::JOIN => {
                let second = self.term(c, frame)?;
                self.join(value, second)?
            }
            code::JOIN_RESOURCES => {
                let second = self.term(c, frame)?;
                let second = self.settle(second)?;
                let (Value::Buffer(first), Value::Buffer(second)) = (value, second) else {
                    return Err(Problem::WrongType);
                };
                // Each list ends with two bytes, and the new one needs only two.
                let [a, b] = [first, second].map(|b| self.heap.length(b).saturating_sub(2));
                let new = self.join_parts([(first, 0, a), (second, 0, b), (second, b, 2)])?;
                self.heap.set_byte(new, a + b, 0x79);
                self.heap.set_byte(new, a + b + 1, 0);
                Value::Buffer(new)
            }
            code::TO_BUFFER => self.as_buffer(value)?,
            code::TO_DECIMAL => self.as_text(value, 10, false)?,
            code::TO_HEXADECIMAL => {
                let digits = self.as_text(value, 16, false)?;
                match (value, digits) {
                    (Value::Integer(_), Value::Text(digits)) => {
                        let prefix = self.heap.add_bytes(b"0x".iter().copied())?;
                        let length = self.heap.length(digits);
                        Value::Text(self.join_parts([(prefix, 0, 2), (digits, 0, length)])?)
                    }
                    _ => digits,
                }
            }
            code::TO_INTEGER => match value {
                Value::Text(block) => Value::Integer(self.trim(self.parse(block, 10))),
                _ => Value::Integer(self.as_integer(value)?),
            },
            code::TO_TEXT => {
                let most = self.integer(c, frame)?;
                let Value::Buffer(block) = value else {
                    return Err(Problem::WrongType);
                };
                let end = self.heap.bytes(block).position(|byte| byte == 0);
                let end = end.unwrap_or(self.heap.length(block));
                let length = end.min(usize::try_from(most).unwrap_or(usize::MAX));
                Value::Text(self.join_parts([(block, 0, length)])?)
            }
            _ => {
                let start = self.integer(c, frame)?;
                let length = self.integer(c, frame)?;
                let (Value::Buffer(block) | Value::Text(block)) = value else {
                    return Err(Problem::WrongType);
                };
                let size = self.heap.length(block) as u64;
                let start = start.min(size);
                let length = length.min(size - start) as usize;
                let new = self.join_parts([(block, start as usize, length)])?;
                match value {
                    Value::Text(_) => Value::Text(new),
                    _ => Value::Buffer(new),
                }
            }
        };
        self.finish(c, frame, result)
    }

    #[inline(never)]
    pub(super) fn other(
        &mut self,
        kind: u8,
        c: &mut Cursor,
        frame: &Frame,
    ) -> Result<Value, Problem> {
        match kind {
            code::STORE | code::COPY => {
                let value = self.term(c, frame)?;
                let target = self.target(c, frame)?;
                self.store(target, value, kind == code::COPY)?;
                Ok(value)
            }
            code::REFERENCE => self.target(c, frame),
            code::INCREMENT | code::DECREMENT => {
                let target = self.target(c, frame)?;
                let old = self.as_integer(target)?;
                let new = match kind {
                    code::INCREMENT => old.wrapping_add(1),
                    _ => old.wrapping_sub(1),
                };
                let new = Value::Integer(self.trim(new));
                self.store(target, new, false)?;
                Ok(new)
            }
            code::NOT | code::HIGHEST_BIT | code::LOWEST_BIT => {
                let value = self.integer(c, frame)?;
                let result = match kind {
                    code::NOT => self.trim(!value),
                    code::HIGHEST_BIT => u64::from(64 - value.leading_zeros()),
                    _ if value == 0 => 0,
                    _ => u64::from(value.trailing_zeros() + 1),
                };
                self.finish(c, frame, Value::Integer(result))
            }
            code::FOLLOW => {
                let value = self.term(c, frame)?;
                if let Value::Text(block) = value {
                    // The name of something.
                    let mut name = [0; 64];
                    let length = self.heap.length(block);
                    for (to, from) in name.iter_mut().zip(self.heap.bytes(block)) {
                        *to = from;
                    }
                    let name = name
                        .get(..length)
                        .and_then(|name| str::from_utf8(name).ok());
                    let name = name.ok_or(Problem::NotFound)?;
                    let id = self.names.find(frame.scope, name);
                    return self.read_node(id.ok_or(Problem::NotFound)?);
                }
                self.settle(value)
            }
            code::NOTIFY => {
                let target = self.target(c, frame)?;
                let value = self.integer(c, frame)?;
                let target = match target {
                    Value::Node(_) => target,
                    _ => self.settle(target)?,
                };
                if let Value::Node(id) = target {
                    self.hardware.notify(id, value);
                }
                Ok(Value::Nothing)
            }
            code::SIZE => {
                let target = self.target(c, frame)?;
                match self.settle(target)? {
                    Value::Text(block) | Value::Buffer(block) | Value::Package(block) => {
                        Ok(Value::Integer(self.heap.length(block) as u64))
                    }
                    Value::Integer(_) => Ok(Value::Integer(self.number_size() as u64)),
                    _ => Err(Problem::WrongType),
                }
            }
            code::INDEX => {
                let value = self.term(c, frame)?;
                let place = self.integer(c, frame)?;
                let (Value::Text(block) | Value::Buffer(block) | Value::Package(block)) =
                    self.settle(value)?
                else {
                    return Err(Problem::WrongType);
                };
                if place >= self.heap.length(block) as u64 {
                    return Err(Problem::NotFound);
                }
                self.finish(c, frame, Value::Element(block, place as u32))
            }
            code::MATCH => self.search(c, frame),
            code::TYPE => {
                let target = self.target(c, frame)?;
                let value = self.settle(target)?;
                Ok(Value::Integer(self.type_of(value)))
            }
            _ => Err(Problem::Unsupported(kind)),
        }
    }

    pub(super) fn type_of(&self, value: Value) -> u64 {
        match value {
            Value::Integer(_) => 1,
            Value::Text(_) => 2,
            Value::Buffer(_) => 3,
            Value::Package(_) => 4,
            Value::Node(id) => match self.kind(id) {
                Kind::Device => 6,
                Kind::Event => 7,
                Kind::Method { .. } | Kind::AsksForSystem => 8,
                Kind::Mutex => 9,
                Kind::Region { .. } => 10,
                Kind::PowerResource => 11,
                Kind::Processor => 12,
                Kind::ThermalZone => 13,
                _ => 0,
            },
            _ => 0,
        }
    }

    /// Finds the first part of a package that is right in two ways.
    #[inline(never)]
    pub(super) fn search(&mut self, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
        let package = self.term(c, frame)?;
        let Value::Package(block) = self.settle(package)? else {
            return Err(Problem::WrongType);
        };
        let first = (self.byte(c)?, self.term(c, frame)?);
        let second = (self.byte(c)?, self.term(c, frame)?);
        let start = self.integer(c, frame)?;
        for place in start..self.heap.length(block) as u64 {
            let element = self.heap.element(block, place as usize);
            let element = element.unwrap_or(Value::Nothing);
            let mut is_right = element != Value::Nothing;
            for (kind, wanted) in [first, second] {
                // Other kinds of values are never right.
                let is_this = kind == 0
                    || self.compare(element, wanted).is_ok_and(|order| match kind {
                        1 => order.is_eq(),
                        2 => order.is_le(),
                        3 => order.is_lt(),
                        4 => order.is_ge(),
                        _ => order.is_gt(),
                    });
                is_right &= is_this;
            }
            if is_right {
                return Ok(Value::Integer(place));
            }
        }
        Ok(self.truth(true))
    }

    #[inline(never)]
    pub(super) fn extended(&mut self, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
        match self.byte(c)? {
            extended::REFERENCE_IF => {
                let found = match self.target(c, frame) {
                    Err(Problem::NotFound) => None,
                    result => Some(result?),
                };
                let target = self.target(c, frame)?;
                if let Some(found) = found {
                    self.store(target, found, true)?;
                }
                Ok(self.truth(found.is_some()))
            }
            // More tables only bring power saving for processors.
            extended::LOAD => {
                self.path(c)?;
                self.target(c, frame)?;
                Ok(Value::Integer(0))
            }
            extended::LOAD_TABLE => {
                for _ in 0..6 {
                    self.term(c, frame)?;
                }
                Ok(Value::Integer(0))
            }
            kind @ (extended::STALL | extended::SLEEP) => {
                let time = self.integer(c, frame)?;
                let unit = if kind == extended::SLEEP { 1000 } else { 1 };
                self.hardware.wait(time.min(5000) * unit);
                Ok(Value::Nothing)
            }
            // Only one method runs at a time, so nobody else can have it.
            extended::ACQUIRE => {
                self.target(c, frame)?;
                c.at += 2;
                Ok(Value::Integer(0))
            }
            extended::SIGNAL | extended::RESET | extended::RELEASE => {
                self.target(c, frame)?;
                Ok(Value::Nothing)
            }
            // For the same reason, nobody could end this.
            extended::WAIT => {
                self.target(c, frame)?;
                self.integer(c, frame)?;
                Ok(self.truth(true))
            }
            extended::FROM_DECIMAL => {
                let value = self.integer(c, frame)?;
                let digit = |i: u32| (value >> (i * 4) & 0xF) * 10u64.pow(i);
                let result = (0..16).map(digit).sum();
                self.finish(c, frame, Value::Integer(result))
            }
            extended::TO_DECIMAL => {
                let value = self.integer(c, frame)?;
                let digit = |i: u32| (value / 10u64.pow(i) % 10) << (i * 4);
                let result = (0..16).map(digit).sum();
                self.finish(c, frame, Value::Integer(result))
            }
            extended::REVISION => Ok(Value::Integer(2)),
            extended::DEBUG => Ok(Value::Nothing),
            extended::FATAL => {
                c.at += 5;
                self.term(c, frame)?;
                Err(Problem::NoHardware)
            }
            // In steps of 100 nanoseconds.
            extended::TIMER => Ok(Value::Integer(self.hardware.time() * 10)),
            kind => Err(Problem::Unsupported(kind)),
        }
    }
}

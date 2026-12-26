//! Reads the code and does what it says.

mod codes;
mod read;
mod terms;
use codes::{code, extended, is_definition, starts_name};

use super::heap::Value;
use super::names::{Kind, NodeId, Source};
use super::{Hardware, Machine, Problem, SLOTS_PER_METHOD};

/// How much of the stack all of this may use.
const MAX_STACK: usize = 40 * 1024;

/// A part of the code, from where it goes on up to its end.
#[derive(Clone, Copy)]
pub struct Cursor {
    pub at: usize,
    pub end: usize,
}

/// What the running code can see.
#[derive(Clone, Copy)]
pub struct Frame {
    /// Where it looks for names, and puts new ones.
    pub scope: NodeId,
    /// Its first variable.
    pub slots: usize,
    /// This is a table, not a method.
    pub is_loading: bool,
}

/// How a block ended.
enum Flow {
    Next,
    Break,
    Continue,
    Return(Value),
}

/// Where a name is in the code, and how to get there.
#[derive(Clone, Copy)]
pub struct Path {
    is_absolute: bool,
    /// How many scopes to go up first.
    up: u32,
    /// Where its parts are, with four letters each.
    first: usize,
    count: usize,
}

/// Roughly where the stack is now.
#[inline(always)]
pub fn stack_position() -> usize {
    let here = 0u8;
    &raw const here as usize
}

// Reading the code.
// Blocks, definitions and methods.
impl<H: Hardware> Machine<'_, H> {
    /// Finds out whether to go on.
    fn check(&mut self) -> Result<(), Problem> {
        let used = self.stack_start.abs_diff(stack_position());
        self.deepest = self.deepest.max(used);
        if used > MAX_STACK {
            return Err(Problem::TooDeep);
        }
        Ok(())
    }

    pub(super) fn block(&mut self, mut c: Cursor, frame: &Frame) -> Result<(), Problem> {
        match self.flow(&mut c, frame)? {
            Flow::Next | Flow::Return(_) => Ok(()),
            Flow::Break | Flow::Continue => Err(Problem::Damaged),
        }
    }

    fn flow(&mut self, c: &mut Cursor, frame: &Frame) -> Result<Flow, Problem> {
        self.check()?;
        while c.at < c.end {
            let first = self.peek(c)?;
            match first {
                code::IF => {
                    c.at += 1;
                    let mut inside = self.package(c)?;
                    let is_true = self.integer(&mut inside, frame)? != 0;
                    let mut chosen = is_true.then_some(inside);
                    if c.at < c.end && self.peek(c)? == code::ELSE {
                        c.at += 1;
                        let other = self.package(c)?;
                        chosen = chosen.or(Some(other));
                    }
                    if let Some(mut chosen) = chosen {
                        match self.flow(&mut chosen, frame)? {
                            Flow::Next => {}
                            flow => return Ok(flow),
                        }
                    }
                }
                code::WHILE => {
                    c.at += 1;
                    let inside = self.package(c)?;
                    loop {
                        let mut inside = inside;
                        if self.integer(&mut inside, frame)? == 0 {
                            break;
                        }
                        match self.flow(&mut inside, frame)? {
                            Flow::Next | Flow::Continue => {}
                            Flow::Break => break,
                            flow => return Ok(flow),
                        }
                        if self.hardware.time() > self.until {
                            return Err(Problem::TooLong);
                        }
                    }
                }
                code::RETURN => {
                    c.at += 1;
                    return Ok(Flow::Return(self.term(c, frame)?));
                }
                code::BREAK => return Ok(Flow::Break),
                code::CONTINUE => return Ok(Flow::Continue),
                code::NOTHING | code::BREAKPOINT => c.at += 1,
                _ => {
                    let second = self.code.get(c.at + 1).copied().unwrap_or(0);
                    if is_definition(first, second) {
                        self.definition(c, frame)?;
                    } else {
                        self.term(c, frame)?;
                    }
                }
            }
        }
        Ok(Flow::Next)
    }

    /// Something with more definitions inside. A problem in there does not matter
    /// for what comes after it.
    #[inline(never)]
    fn scope(&mut self, inside: Cursor, id: NodeId, frame: &Frame) -> Result<(), Problem> {
        let inner = Frame {
            scope: id,
            ..*frame
        };
        match self.block(inside, &inner) {
            Err(problem) if frame.is_loading => self.skip(problem, inside.at),
            result => return result,
        }
        Ok(())
    }

    #[inline(never)]
    fn definition(&mut self, c: &mut Cursor, frame: &Frame) -> Result<(), Problem> {
        match self.byte(c)? {
            code::ALIAS => {
                let old = self.path(c)?;
                let new = self.path(c)?;
                let target = self.resolve(&old, frame.scope)?;
                self.define(&new, frame, Kind::Alias(target))?;
            }
            code::NAME => {
                let path = self.path(c)?;
                let value = self.term(c, frame)?;
                let value = self.heap.copy(value, 8)?;
                self.define(&path, frame, Kind::Value(value))?;
            }
            code::SCOPE => {
                let mut inside = self.package(c)?;
                let path = self.path(&mut inside)?;
                match self.resolve(&path, frame.scope) {
                    Ok(id) => self.scope(inside, id, frame)?,
                    Err(problem) if frame.is_loading => self.skip(problem, inside.at),
                    Err(problem) => return Err(problem),
                }
            }
            code::METHOD => {
                let mut inside = self.package(c)?;
                let path = self.path(&mut inside)?;
                let arguments = self.byte(&mut inside)? & 0b111;
                let kind = Kind::Method {
                    start: inside.at as u32,
                    end: inside.end as u32,
                    arguments,
                };
                self.define(&path, frame, kind)?;
            }
            code::EXTERNAL => {
                self.path(c)?;
                c.at += 2;
            }
            code::EXTENDED => self.extended_definition(c, frame)?,
            kind => {
                let size = match kind {
                    code::BIT_FIELD => 1,
                    code::BYTE_FIELD => 8,
                    code::WORD_FIELD => 16,
                    code::DOUBLE_FIELD => 32,
                    _ => 64,
                };
                let buffer = self.term(c, frame)?;
                let place = self.integer(c, frame)?;
                // Only the smallest one counts in bits.
                let unit = if size == 1 { 1 } else { 8 };
                self.buffer_field(c, frame, buffer, place.saturating_mul(unit), size)?;
            }
        }
        Ok(())
    }

    fn buffer_field(
        &mut self,
        c: &mut Cursor,
        frame: &Frame,
        buffer: Value,
        offset: u64,
        length: u64,
    ) -> Result<(), Problem> {
        let (Value::Buffer(block) | Value::Text(block)) = self.settle(buffer)? else {
            return Err(Problem::WrongType);
        };
        let path = self.path(c)?;
        let size = self.heap.length(block) as u64 * 8;
        if offset.checked_add(length).is_none_or(|end| end > size) {
            return Err(Problem::NotFound);
        }
        let kind = Kind::BufferField {
            block,
            offset: offset as u32,
            length: length as u32,
        };
        self.define(&path, frame, kind)?;
        Ok(())
    }

    #[inline(never)]
    fn extended_definition(&mut self, c: &mut Cursor, frame: &Frame) -> Result<(), Problem> {
        match self.byte(c)? {
            extended::MUTEX => {
                let path = self.path(c)?;
                c.at += 1;
                self.define(&path, frame, Kind::Mutex)?;
            }
            extended::EVENT => {
                let path = self.path(c)?;
                self.define(&path, frame, Kind::Event)?;
            }
            extended::FIELD_OF => {
                let buffer = self.term(c, frame)?;
                let offset = self.integer(c, frame)?;
                let length = self.integer(c, frame)?;
                self.buffer_field(c, frame, buffer, offset, length)?;
            }
            extended::REGION => {
                let path = self.path(c)?;
                let space = self.byte(c)?;
                let address = self.integer(c, frame)?;
                let length = self.integer(c, frame)?;
                let kind = Kind::Region {
                    space,
                    address,
                    length,
                };
                self.define(&path, frame, kind)?;
            }
            extended::TABLE_REGION => {
                let path = self.path(c)?;
                for _ in 0..3 {
                    self.term(c, frame)?;
                }
                let kind = Kind::Region {
                    space: u8::MAX,
                    address: 0,
                    length: 0,
                };
                self.define(&path, frame, kind)?;
            }
            kind @ (extended::FIELD | extended::INDEX_FIELD | extended::BANK_FIELD) => {
                let mut inside = self.package(c)?;
                let first = self.path(&mut inside)?;
                let first = self.resolve(&first, frame.scope);
                let source = if kind == extended::FIELD {
                    first.map(Source::Region)
                } else {
                    let second = self.path(&mut inside)?;
                    let second = self.resolve(&second, frame.scope);
                    if kind == extended::INDEX_FIELD {
                        first.and_then(|index| second.map(|data| Source::Index { index, data }))
                    } else {
                        let value = self.integer(&mut inside, frame)? as u32;
                        first.and_then(|region| {
                            second.map(|bank| Source::Bank {
                                region,
                                bank,
                                value,
                            })
                        })
                    }
                };
                let result = source.and_then(|source| {
                    let flags = self.byte(&mut inside)?;
                    self.field_list(inside, frame, source, flags)
                });
                match result {
                    Err(problem) if frame.is_loading => self.skip(problem, inside.at),
                    result => result?,
                }
            }
            kind => {
                let mut inside = self.package(c)?;
                let path = self.path(&mut inside)?;
                let kind = match kind {
                    extended::DEVICE => Kind::Device,
                    extended::PROCESSOR => {
                        inside.at += 6;
                        Kind::Processor
                    }
                    extended::POWER_RESOURCE => {
                        inside.at += 3;
                        Kind::PowerResource
                    }
                    extended::THERMAL_ZONE => Kind::ThermalZone,
                    _ => return Err(Problem::Unsupported(kind)),
                };
                match self.define(&path, frame, kind) {
                    Ok(id) => self.scope(inside, id, frame)?,
                    Err(problem) if frame.is_loading => self.skip(problem, inside.at),
                    Err(problem) => return Err(problem),
                }
            }
        }
        Ok(())
    }

    #[inline(never)]
    pub(super) fn call(&mut self, id: NodeId, arguments: &[Value]) -> Result<Value, Problem> {
        let Kind::Method { start, end, .. } = self.names.kind(id)? else {
            return Err(Problem::WrongType);
        };
        let slots = self.used_slots;
        let own = self
            .slots
            .get_mut(slots..slots + SLOTS_PER_METHOD)
            .ok_or(Problem::TooDeep)?;
        own.fill(Value::Nothing);
        own[8..8 + arguments.len()].copy_from_slice(arguments);
        self.used_slots += SLOTS_PER_METHOD;
        // Everything that a method defines is gone after it.
        let count = self.names.count();
        let frame = Frame {
            scope: id,
            slots,
            is_loading: false,
        };
        let mut c = Cursor {
            at: start as usize,
            end: end as usize,
        };
        let result = self.flow(&mut c, &frame).and_then(|flow| match flow {
            // Variables are gone as well, so this needs what is in them.
            Flow::Return(value @ Value::Slot(_)) => self.settle(value),
            Flow::Return(value) => Ok(value),
            _ => Ok(Value::Nothing),
        });
        self.names.truncate(count);
        self.used_slots = slots;
        result
    }

    /// Something that starts with a name: a value, a device, or a call.
    #[inline(never)]
    fn named(&mut self, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
        let path = self.path(c)?;
        let id = self.resolve(&path, frame.scope)?;
        match self.names.kind(id)? {
            Kind::Method { arguments, .. } => {
                let mut values = [Value::Nothing; 7];
                let count = usize::from(arguments);
                for value in &mut values[..count] {
                    *value = self.term(c, frame)?;
                }
                self.call(id, &values[..count])
            }
            Kind::AsksForSystem => {
                let name = self.term(c, frame)?;
                let is_known = self.is_known_system(name)?;
                Ok(Value::Integer(if is_known {
                    self.trim(u64::MAX)
                } else {
                    0
                }))
            }
            _ => self.read_node(id),
        }
    }

    /// Firmware is only ever tested with Windows, and turns off the touchpad and
    /// more for anything else. So every other system claims to be that, too.
    fn is_known_system(&mut self, name: Value) -> Result<bool, Problem> {
        const NEWEST: u64 = 2022;
        let Value::Text(block) = self.settle(name)? else {
            return Ok(false);
        };
        let mut start = self.heap.bytes(block);
        if !b"Windows 20".iter().all(|&byte| start.next() == Some(byte)) {
            return Ok(false);
        }
        let year = [8, 9, 10, 11].map(|place| self.heap.byte(block, place));
        let year = year.iter().fold(0, |year, digit| {
            year * 10 + u64::from(digit.wrapping_sub(b'0'))
        });
        Ok(year <= NEWEST)
    }
}

// Everything that has a value.

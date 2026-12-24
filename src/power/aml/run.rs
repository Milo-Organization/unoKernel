//! Reads the code and does what it says.

use super::heap::Value;
use super::names::{Kind, Name, NodeId, ROOT, Source};
use super::{Hardware, Machine, Problem, SLOTS_PER_METHOD};
use core::cmp::Ordering;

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

mod code {
    pub const ZERO: u8 = 0x00;
    pub const ONE: u8 = 0x01;
    pub const ALIAS: u8 = 0x06;
    pub const NAME: u8 = 0x08;
    pub const BYTE: u8 = 0x0A;
    pub const WORD: u8 = 0x0B;
    pub const DOUBLE: u8 = 0x0C;
    pub const TEXT: u8 = 0x0D;
    pub const QUAD: u8 = 0x0E;
    pub const SCOPE: u8 = 0x10;
    pub const BUFFER: u8 = 0x11;
    pub const PACKAGE: u8 = 0x12;
    pub const LONG_PACKAGE: u8 = 0x13;
    pub const METHOD: u8 = 0x14;
    pub const EXTERNAL: u8 = 0x15;
    pub const TWO_PARTS: u8 = 0x2E;
    pub const MANY_PARTS: u8 = 0x2F;
    /// The next byte says what this is.
    pub const EXTENDED: u8 = 0x5B;
    pub const VARIABLE: u8 = 0x60;
    pub const ARGUMENT: u8 = 0x68;
    pub const STORE: u8 = 0x70;
    pub const REFERENCE: u8 = 0x71;
    pub const ADD: u8 = 0x72;
    pub const JOIN: u8 = 0x73;
    pub const SUBTRACT: u8 = 0x74;
    pub const INCREMENT: u8 = 0x75;
    pub const DECREMENT: u8 = 0x76;
    pub const MULTIPLY: u8 = 0x77;
    pub const DIVIDE: u8 = 0x78;
    pub const SHIFT_LEFT: u8 = 0x79;
    pub const SHIFT_RIGHT: u8 = 0x7A;
    pub const AND: u8 = 0x7B;
    pub const NOT_AND: u8 = 0x7C;
    pub const OR: u8 = 0x7D;
    pub const NOT_OR: u8 = 0x7E;
    pub const EXCLUSIVE_OR: u8 = 0x7F;
    pub const NOT: u8 = 0x80;
    pub const HIGHEST_BIT: u8 = 0x81;
    pub const LOWEST_BIT: u8 = 0x82;
    pub const FOLLOW: u8 = 0x83;
    pub const JOIN_RESOURCES: u8 = 0x84;
    pub const REMAINDER: u8 = 0x85;
    pub const NOTIFY: u8 = 0x86;
    pub const SIZE: u8 = 0x87;
    pub const INDEX: u8 = 0x88;
    pub const MATCH: u8 = 0x89;
    pub const DOUBLE_FIELD: u8 = 0x8A;
    pub const WORD_FIELD: u8 = 0x8B;
    pub const BYTE_FIELD: u8 = 0x8C;
    pub const BIT_FIELD: u8 = 0x8D;
    pub const TYPE: u8 = 0x8E;
    pub const QUAD_FIELD: u8 = 0x8F;
    pub const BOTH: u8 = 0x90;
    pub const EITHER: u8 = 0x91;
    pub const IS_ZERO: u8 = 0x92;
    pub const EQUAL: u8 = 0x93;
    pub const GREATER: u8 = 0x94;
    pub const LESS: u8 = 0x95;
    pub const TO_BUFFER: u8 = 0x96;
    pub const TO_DECIMAL: u8 = 0x97;
    pub const TO_HEXADECIMAL: u8 = 0x98;
    pub const TO_INTEGER: u8 = 0x99;
    pub const TO_TEXT: u8 = 0x9C;
    pub const COPY: u8 = 0x9D;
    pub const MIDDLE: u8 = 0x9E;
    pub const CONTINUE: u8 = 0x9F;
    pub const IF: u8 = 0xA0;
    pub const ELSE: u8 = 0xA1;
    pub const WHILE: u8 = 0xA2;
    pub const NOTHING: u8 = 0xA3;
    pub const RETURN: u8 = 0xA4;
    pub const BREAK: u8 = 0xA5;
    pub const BREAKPOINT: u8 = 0xCC;
    pub const ONES: u8 = 0xFF;
}

/// The second byte after `EXTENDED`.
mod extended {
    pub const MUTEX: u8 = 0x01;
    pub const EVENT: u8 = 0x02;
    pub const REFERENCE_IF: u8 = 0x12;
    pub const FIELD_OF: u8 = 0x13;
    pub const LOAD_TABLE: u8 = 0x1F;
    pub const LOAD: u8 = 0x20;
    pub const STALL: u8 = 0x21;
    pub const SLEEP: u8 = 0x22;
    pub const ACQUIRE: u8 = 0x23;
    pub const SIGNAL: u8 = 0x24;
    pub const WAIT: u8 = 0x25;
    pub const RESET: u8 = 0x26;
    pub const RELEASE: u8 = 0x27;
    pub const FROM_DECIMAL: u8 = 0x28;
    pub const TO_DECIMAL: u8 = 0x29;
    pub const REVISION: u8 = 0x30;
    pub const DEBUG: u8 = 0x31;
    pub const FATAL: u8 = 0x32;
    pub const TIMER: u8 = 0x33;
    pub const REGION: u8 = 0x80;
    pub const FIELD: u8 = 0x81;
    pub const DEVICE: u8 = 0x82;
    pub const PROCESSOR: u8 = 0x83;
    pub const POWER_RESOURCE: u8 = 0x84;
    pub const THERMAL_ZONE: u8 = 0x85;
    pub const INDEX_FIELD: u8 = 0x86;
    pub const BANK_FIELD: u8 = 0x87;
    pub const TABLE_REGION: u8 = 0x88;
}

fn starts_name(byte: u8) -> bool {
    matches!(
        byte,
        b'A'..=b'Z' | b'_' | b'\\' | b'^' | code::TWO_PARTS | code::MANY_PARTS
    )
}

/// These add something with a name.
fn is_definition(first: u8, second: u8) -> bool {
    match first {
        code::ALIAS | code::NAME | code::SCOPE | code::METHOD | code::EXTERNAL => true,
        code::DOUBLE_FIELD | code::WORD_FIELD | code::BYTE_FIELD => true,
        code::BIT_FIELD | code::QUAD_FIELD => true,
        code::EXTENDED => matches!(
            second,
            extended::MUTEX | extended::EVENT | extended::FIELD_OF | extended::REGION
                ..=extended::TABLE_REGION
        ),
        _ => false,
    }
}

// Reading the code.
impl<H: Hardware> Machine<'_, H> {
    pub(super) fn peek(&self, c: &Cursor) -> Result<u8, Problem> {
        self.code.get(c.at).copied().ok_or(Problem::Damaged)
    }

    pub(super) fn byte(&self, c: &mut Cursor) -> Result<u8, Problem> {
        let byte = self.peek(c)?;
        c.at += 1;
        Ok(byte)
    }

    fn number(&self, c: &mut Cursor, size: usize) -> Result<u64, Problem> {
        let bytes = self.code.get(c.at..c.at + size).ok_or(Problem::Damaged)?;
        c.at += size;
        let bytes = bytes.iter().rev();
        Ok(bytes.fold(0, |number, &byte| number << 8 | u64::from(byte)))
    }

    /// The two upper bits of the first byte say how many more there are.
    pub(super) fn length(&self, c: &mut Cursor) -> Result<u32, Problem> {
        let first = u32::from(self.byte(c)?);
        let count = first >> 6;
        if count == 0 {
            return Ok(first);
        }
        let rest = self.number(c, count as usize)? as u32;
        Ok(first & 0xF | rest << 4)
    }

    /// Skips something that says how long it is, and returns what is inside.
    pub(super) fn package(&self, c: &mut Cursor) -> Result<Cursor, Problem> {
        let start = c.at;
        let end = start + self.length(c)? as usize;
        if end < c.at || end > self.code.len() {
            return Err(Problem::Damaged);
        }
        let inside = Cursor { at: c.at, end };
        c.at = end;
        Ok(inside)
    }

    pub(super) fn segment(&self, c: &mut Cursor) -> Result<Name, Problem> {
        let name = self.code.get(c.at..c.at + 4).ok_or(Problem::Damaged)?;
        if !name
            .iter()
            .all(|byte| matches!(byte, b'A'..=b'Z' | b'0'..=b'9' | b'_'))
        {
            return Err(Problem::Damaged);
        }
        c.at += 4;
        Ok([name[0], name[1], name[2], name[3]])
    }

    pub(super) fn path(&self, c: &mut Cursor) -> Result<Path, Problem> {
        let mut path = Path {
            is_absolute: false,
            up: 0,
            first: 0,
            count: 1,
        };
        if self.peek(c)? == b'\\' {
            path.is_absolute = true;
            c.at += 1;
        }
        while self.peek(c)? == b'^' {
            path.up += 1;
            c.at += 1;
        }
        match self.peek(c)? {
            code::ZERO => {
                path.count = 0;
                c.at += 1;
            }
            code::TWO_PARTS => {
                path.count = 2;
                c.at += 1;
            }
            code::MANY_PARTS => {
                c.at += 1;
                path.count = self.byte(c)?.into();
            }
            _ => {}
        }
        path.first = c.at;
        for _ in 0..path.count {
            self.segment(c)?;
        }
        Ok(path)
    }

    fn part(&self, path: &Path, place: usize) -> Result<Name, Problem> {
        let at = path.first + place * 4;
        self.segment(&mut Cursor { at, end: at + 4 })
    }

    fn start_of(&self, path: &Path, scope: NodeId) -> Result<NodeId, Problem> {
        let mut scope = if path.is_absolute { ROOT } else { scope };
        for _ in 0..path.up {
            scope = self.names.parent(scope).ok_or(Problem::NotFound)?;
        }
        Ok(scope)
    }

    fn resolve(&self, path: &Path, scope: NodeId) -> Result<NodeId, Problem> {
        let start = self.start_of(path, scope)?;
        if path.count == 1 && !path.is_absolute && path.up == 0 {
            let name = self.part(path, 0)?;
            return self.names.search(start, name).ok_or(Problem::NotFound);
        }
        (0..path.count).try_fold(start, |scope, place| {
            let name = self.part(path, place)?;
            self.names.child(scope, name).ok_or(Problem::NotFound)
        })
    }

    pub(super) fn resolve_path(&self, at: u32, scope: NodeId) -> Result<NodeId, Problem> {
        let at = at as usize;
        let path = self.path(&mut Cursor { at, end: at })?;
        self.resolve(&path, scope)
    }

    /// Adds something with a new name.
    fn define(&mut self, path: &Path, frame: &Frame, kind: Kind) -> Result<NodeId, Problem> {
        let last = path.count.checked_sub(1).ok_or(Problem::Damaged)?;
        let start = self.start_of(path, frame.scope)?;
        let scope = (0..last).try_fold(start, |scope, place| {
            let name = self.part(path, place)?;
            self.names.child(scope, name).ok_or(Problem::NotFound)
        })?;
        let name = self.part(path, last)?;
        // The first table that has something wins.
        if frame.is_loading
            && let Some(old) = self.names.child(scope, name)
        {
            return Ok(old);
        }
        self.names.add(scope, name, kind)
    }
}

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
impl<H: Hardware> Machine<'_, H> {
    pub(super) fn integer(&mut self, c: &mut Cursor, frame: &Frame) -> Result<u64, Problem> {
        let value = self.term(c, frame)?;
        self.as_integer(value)
    }

    /// Where a result goes, as a reference.
    fn target(&mut self, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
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

    fn store(&mut self, target: Value, value: Value, is_exact: bool) -> Result<(), Problem> {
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

    fn is_data(&self, id: NodeId) -> bool {
        matches!(
            self.kind(id),
            Kind::Value(_) | Kind::Field { .. } | Kind::BufferField { .. }
        )
    }

    /// Stores a result, and passes it on.
    fn finish(&mut self, c: &mut Cursor, frame: &Frame, value: Value) -> Result<Value, Problem> {
        if self.peek(c)? == code::ZERO {
            c.at += 1;
            return Ok(value);
        }
        let target = self.target(c, frame)?;
        self.store(target, value, false)?;
        Ok(value)
    }

    fn truth(&self, is_true: bool) -> Value {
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
    fn literal(&mut self, kind: u8, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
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
    fn calculate(&mut self, kind: u8, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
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
    fn decide(&mut self, kind: u8, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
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
    fn transform(&mut self, kind: u8, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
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
    fn other(&mut self, kind: u8, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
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

    fn type_of(&self, value: Value) -> u64 {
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
    fn search(&mut self, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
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
    fn extended(&mut self, c: &mut Cursor, frame: &Frame) -> Result<Value, Problem> {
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

//! Fields: names for a few bits of a register, of memory or of a buffer.

use super::heap::{Block, Value};
use super::names::{Kind, NodeId, Source};
use super::run::Frame;
use super::{CONTROLLER, Hardware, Machine, Problem, Space};

/// What happens to the other bits when some of them change.
const KEEP: u8 = 0;
const ONES: u8 = 1;

fn ones(count: u32) -> u64 {
    if count >= 64 {
        u64::MAX
    } else {
        (1 << count) - 1
    }
}

/// How many bits the hardware wants to be read and written together.
fn width_of(flags: u8) -> u32 {
    match flags & 0xF {
        2 => 16,
        3 => 32,
        4 => 64,
        _ => 8,
    }
}

impl<H: Hardware> Machine<'_, H> {
    pub(super) fn read_node(&mut self, id: NodeId) -> Result<Value, Problem> {
        let longest = self.number_size() as u32 * 8;
        match self.names.kind(id)? {
            Kind::Value(value) => Ok(value),
            Kind::Field {
                source,
                offset,
                length,
                flags,
            } => {
                if length <= longest {
                    let number = self.read_bits(source, flags, offset, length)?;
                    return Ok(Value::Integer(number));
                }
                let new = self.heap.new_bytes(length.div_ceil(8) as usize)?;
                for start in (0..length).step_by(64) {
                    let count = (length - start).min(64);
                    let bits = self.read_bits(source, flags, offset + start, count)?;
                    for (i, byte) in bits.to_le_bytes().into_iter().enumerate() {
                        self.heap.set_byte(new, start as usize / 8 + i, byte);
                    }
                }
                Ok(Value::Buffer(new))
            }
            Kind::BufferField {
                block,
                offset,
                length,
            } => {
                if length <= longest {
                    let number = (0..length).step_by(8).fold(0, |number, place| {
                        let byte = self.buffer_bits(block, offset + place, length - place);
                        number | u64::from(byte) << place
                    });
                    return Ok(Value::Integer(number));
                }
                let new = self.heap.new_bytes(length.div_ceil(8) as usize)?;
                for place in (0..length).step_by(8) {
                    let byte = self.buffer_bits(block, offset + place, length - place);
                    self.heap.set_byte(new, place as usize / 8, byte);
                }
                Ok(Value::Buffer(new))
            }
            _ => Ok(Value::Node(id)),
        }
    }

    /// Reads up to 8 bits, which can start anywhere in a byte.
    fn buffer_bits(&self, block: Block, offset: u32, length: u32) -> u8 {
        let first = offset as usize / 8;
        let bytes = [first, first + 1].map(|place| self.heap.byte(block, place));
        (u16::from_le_bytes(bytes) >> (offset % 8)) as u8 & ones(length.min(8)) as u8
    }

    /// Changes something with a name. The value turns into the kind that is there
    /// already, unless `is_exact`.
    pub(super) fn write_node(
        &mut self,
        id: NodeId,
        value: Value,
        is_exact: bool,
    ) -> Result<(), Problem> {
        match self.names.kind(id)? {
            Kind::Value(old) => {
                let new = match old {
                    Value::Integer(_) | Value::Text(_) if !is_exact => self.convert(value, old)?,
                    Value::Buffer(block) if !is_exact && self.heap.length(block) > 0 => {
                        // The size stays, because fields can lead to it.
                        let Value::Buffer(from) = self.as_buffer(value)? else {
                            return Err(Problem::WrongType);
                        };
                        for place in 0..self.heap.length(block) {
                            let byte = self.heap.byte(from, place);
                            self.heap.set_byte(block, place, byte);
                        }
                        return Ok(());
                    }
                    _ => value,
                };
                let new = self.heap.copy(new, 8)?;
                self.names.set_kind(id, Kind::Value(new));
                Ok(())
            }
            Kind::Field {
                source,
                offset,
                length,
                flags,
            } => {
                let value = self.settle(value)?;
                if let Value::Integer(number) = value
                    && length <= 64
                {
                    return self.write_bits(source, flags, offset, length, number);
                }
                let Value::Buffer(block) = self.as_buffer(value)? else {
                    return Err(Problem::WrongType);
                };
                for start in (0..length).step_by(64) {
                    let count = (length - start).min(64);
                    let byte = |i: usize| self.heap.byte(block, start as usize / 8 + i);
                    let bits = u64::from_le_bytes(core::array::from_fn(byte));
                    self.write_bits(source, flags, offset + start, count, bits)?;
                }
                Ok(())
            }
            Kind::BufferField {
                block,
                offset,
                length,
            } => {
                let Value::Buffer(from) = self.as_buffer(value)? else {
                    return Err(Problem::WrongType);
                };
                for place in 0..length {
                    let bit = self.heap.byte(from, place as usize / 8) >> (place % 8) & 1;
                    let to = offset + place;
                    let old = self.heap.byte(block, to as usize / 8) & !(1 << (to % 8));
                    self.heap
                        .set_byte(block, to as usize / 8, old | bit << (to % 8));
                }
                Ok(())
            }
            _ => Err(Problem::WrongType),
        }
    }

    /// Reads up to 64 bits.
    fn read_bits(
        &mut self,
        source: Source,
        flags: u8,
        offset: u32,
        length: u32,
    ) -> Result<u64, Problem> {
        let width = width_of(flags);
        let (mut value, mut done) = (0, 0);
        while done < length {
            let place = offset + done;
            let count = (width - place % width).min(length - done);
            let unit = self.read_unit(source, place / width, width)?;
            value |= (unit >> (place % width) & ones(count)) << done;
            done += count;
        }
        Ok(value)
    }

    fn write_bits(
        &mut self,
        source: Source,
        flags: u8,
        offset: u32,
        length: u32,
        value: u64,
    ) -> Result<(), Problem> {
        let width = width_of(flags);
        let mut done = 0;
        while done < length {
            let place = offset + done;
            let count = (width - place % width).min(length - done);
            let mask = ones(count) << (place % width);
            let rest = match flags >> 5 & 0b11 {
                _ if count == width => 0,
                KEEP => self.read_unit(source, place / width, width)?,
                ONES => u64::MAX,
                _ => 0,
            };
            let unit = rest & !mask | (value >> done) << (place % width) & mask;
            self.write_unit(source, place / width, width, unit & ones(width))?;
            done += count;
        }
        Ok(())
    }

    fn read_unit(&mut self, source: Source, unit: u32, width: u32) -> Result<u64, Problem> {
        let region = match source {
            Source::Region(region) => region,
            Source::Bank {
                region,
                bank,
                value,
            } => {
                self.write_node(bank, Value::Integer(value.into()), false)?;
                region
            }
            Source::Index { index, data } => {
                let place = Value::Integer(u64::from(unit * width / 8));
                self.write_node(index, place, false)?;
                let value = self.read_node(data)?;
                return self.as_integer(value);
            }
        };
        let (space, address) = self.locate(region, unit, width)?;
        self.hardware.read(space, address, (width / 8) as u8)
    }

    fn write_unit(
        &mut self,
        source: Source,
        unit: u32,
        width: u32,
        value: u64,
    ) -> Result<(), Problem> {
        let region = match source {
            Source::Region(region) => region,
            Source::Bank {
                region,
                bank,
                value,
            } => {
                self.write_node(bank, Value::Integer(value.into()), false)?;
                region
            }
            Source::Index { index, data } => {
                let place = Value::Integer(u64::from(unit * width / 8));
                self.write_node(index, place, false)?;
                return self.write_node(data, Value::Integer(value), false);
            }
        };
        let (space, address) = self.locate(region, unit, width)?;
        self.hardware
            .write(space, address, (width / 8) as u8, value)
    }

    fn locate(&mut self, region: NodeId, unit: u32, width: u32) -> Result<(Space, u64), Problem> {
        let Kind::Region {
            space,
            address,
            length,
        } = self.names.kind(region)?
        else {
            return Err(Problem::WrongType);
        };
        let offset = u64::from(unit) * u64::from(width / 8);
        if offset >= length {
            return Err(Problem::NoHardware);
        }
        let space = match space {
            0 => Space::Memory,
            1 => Space::Ports,
            2 => self.find_on_bus(region)?,
            CONTROLLER => Space::Controller,
            _ => return Err(Problem::NoHardware),
        };
        let address = address.checked_add(offset).ok_or(Problem::NoHardware)?;
        Ok((space, address))
    }

    /// Finds the PCI device that some registers belong to. The names around them
    /// say how to get there: each device has its own place on the bus of the one
    /// above it.
    fn find_on_bus(&mut self, region: NodeId) -> Result<Space, Problem> {
        const MAX_BRIDGES: usize = 8;
        const BUS_BEHIND: u64 = 0x19;

        let mut places = [0; MAX_BRIDGES];
        let mut count = 0;
        let mut bus = 0;
        let mut next = self.names.parent(region);
        while let Some(id) = next {
            if self.kind(id) == Kind::Device {
                // Only the bridge at the top is not on a bus itself.
                if self.is_bus(id) {
                    bus = match self.names.find(id, "_BBN") {
                        Some(number) => {
                            let number = self.read_or_call(number)?;
                            self.as_integer(number)? as u8
                        }
                        None => 0,
                    };
                    break;
                }
                if let Some(address) = self.names.find(id, "_ADR") {
                    let address = self.read_or_call(address)?;
                    let address = self.as_integer(address)?;
                    *places.get_mut(count).ok_or(Problem::TooDeep)? = address;
                    count += 1;
                }
            }
            next = self.names.parent(id);
        }
        // The bridge at the top has settings, too, in the first place.
        let first = Space::Pci {
            bus,
            slot: 0,
            function: 0,
        };
        let mut found = next.map(|_| first).ok_or(Problem::NoHardware);
        for (left, address) in places[..count].iter().enumerate().rev() {
            let (slot, function) = ((address >> 16) as u8 & 0x1F, *address as u8 & 7);
            let space = Space::Pci {
                bus,
                slot,
                function,
            };
            if left > 0 {
                bus = self.hardware.read(space, BUS_BEHIND, 1)? as u8;
            }
            found = Ok(space);
        }
        found
    }

    fn is_bus(&mut self, id: NodeId) -> bool {
        ["_HID", "_CID"].into_iter().any(|name| {
            let id = self.names.find(id, name);
            let value = id.and_then(|id| self.read_or_call(id).ok());
            value.is_some_and(|value| {
                self.is_identifier(value, "PNP0A03") || self.is_identifier(value, "PNP0A08")
            })
        })
    }

    pub(super) fn read_or_call(&mut self, id: NodeId) -> Result<Value, Problem> {
        match self.names.kind(id)? {
            Kind::Method { .. } => self.call(id, &[]),
            _ => self.read_node(id),
        }
    }

    /// The names of the fields of a region, with how long each of them is.
    pub(super) fn field_list(
        &mut self,
        mut c: super::run::Cursor,
        frame: &Frame,
        source: Source,
        mut flags: u8,
    ) -> Result<(), Problem> {
        const GAP: u8 = 0;
        const ACCESS: u8 = 1;
        const CONNECTION: u8 = 2;
        const LONG_ACCESS: u8 = 3;
        const BUFFER: u8 = 0x11;

        let mut offset = 0u32;
        while c.at < c.end {
            match self.peek(&c)? {
                GAP => {
                    c.at += 1;
                    let length = self.length(&mut c)?;
                    offset = offset.checked_add(length).ok_or(Problem::Damaged)?;
                }
                kind @ (ACCESS | LONG_ACCESS) => {
                    c.at += 1;
                    flags = flags & 0xF0 | self.byte(&mut c)? & 0xF;
                    c.at += if kind == ACCESS { 1 } else { 2 };
                }
                CONNECTION => {
                    c.at += 1;
                    if self.peek(&c)? == BUFFER {
                        c.at += 1;
                        self.package(&mut c)?;
                    } else {
                        self.path(&mut c)?;
                    }
                }
                _ => {
                    let name = self.segment(&mut c)?;
                    let length = self.length(&mut c)?;
                    let kind = Kind::Field {
                        source,
                        offset,
                        length,
                        flags,
                    };
                    self.names.add(frame.scope, name, kind)?;
                    offset = offset.checked_add(length).ok_or(Problem::Damaged)?;
                }
            }
        }
        Ok(())
    }
}

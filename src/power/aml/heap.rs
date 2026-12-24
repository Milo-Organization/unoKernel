//! Memory for text, buffers and packages. New ones go behind the last one. When
//! it gets full, everything that is still in use moves to the other half.

use super::Problem;

/// Where something is in the heap.
pub type Block = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Nothing,
    Integer(u64),
    Text(Block),
    Buffer(Block),
    Package(Block),
    /// Something that has a name.
    Node(u32),
    /// One part of a package, buffer or text.
    Element(Block, u32),
    /// A variable of a method that is running.
    Slot(u32),
    /// A name in a package, which may not exist yet: where it is in the code, and
    /// the scope to look in.
    Path(u32, u32),
}

/// A block has two words in front of it: its length and kind, and where it moved.
const HEADER: usize = 2;
const IS_PACKAGE: u64 = 1 << 32;
const WORDS_PER_VALUE: usize = 2;

pub struct Heap<'a> {
    words: &'a mut [u64],
    /// Where the half in use starts, and where the next block goes.
    start: usize,
    next: usize,
}

impl<'a> Heap<'a> {
    pub fn new(words: &'a mut [u64]) -> Self {
        Self {
            words,
            start: 0,
            next: 1, // Zero stands for "it did not move".
        }
    }

    fn half(&self) -> usize {
        self.words.len() / 2
    }

    pub fn is_half_full(&self) -> bool {
        self.next - self.start > self.half() / 2
    }

    fn add(&mut self, header: u64, size: usize) -> Result<Block, Problem> {
        let block = self.next;
        let end = block + HEADER + size;
        if end > self.start + self.half() {
            return Err(Problem::NoMemory);
        }
        self.words[block..end].fill(0);
        self.words[block] = header;
        self.next = end;
        Ok(block as Block)
    }

    pub fn new_bytes(&mut self, length: usize) -> Result<Block, Problem> {
        // This also keeps the length away from the flags.
        if length > self.words.len() * 8 {
            return Err(Problem::NoMemory);
        }
        self.add(length as u64, length.div_ceil(8))
    }

    pub fn new_package(&mut self, count: usize) -> Result<Block, Problem> {
        if count > self.words.len() {
            return Err(Problem::NoMemory);
        }
        self.add(count as u64 | IS_PACKAGE, count * WORDS_PER_VALUE)
    }

    pub fn add_bytes(
        &mut self,
        bytes: impl ExactSizeIterator<Item = u8>,
    ) -> Result<Block, Problem> {
        let block = self.new_bytes(bytes.len())?;
        for (place, byte) in bytes.enumerate() {
            self.set_byte(block, place, byte);
        }
        Ok(block)
    }

    pub fn length(&self, block: Block) -> usize {
        self.words[block as usize] as u32 as usize
    }

    pub fn is_package(&self, block: Block) -> bool {
        self.words[block as usize] & IS_PACKAGE != 0
    }

    /// Zero for everything behind the end.
    pub fn byte(&self, block: Block, place: usize) -> u8 {
        if place >= self.length(block) {
            return 0;
        }
        (self.words[block as usize + HEADER + place / 8] >> (place % 8 * 8)) as u8
    }

    pub fn set_byte(&mut self, block: Block, place: usize, byte: u8) {
        if place < self.length(block) {
            let word = &mut self.words[block as usize + HEADER + place / 8];
            let shift = place % 8 * 8;
            *word = *word & !(0xFF << shift) | u64::from(byte) << shift;
        }
    }

    pub fn bytes(&self, block: Block) -> impl ExactSizeIterator<Item = u8> + '_ {
        (0..self.length(block)).map(move |place| self.byte(block, place))
    }

    pub fn element(&self, block: Block, place: usize) -> Option<Value> {
        let place = (place < self.length(block)).then_some(place)?;
        let first = block as usize + HEADER + place * WORDS_PER_VALUE;
        Some(decode([self.words[first], self.words[first + 1]]))
    }

    pub fn set_element(&mut self, block: Block, place: usize, value: Value) {
        if place < self.length(block) {
            let first = block as usize + HEADER + place * WORDS_PER_VALUE;
            self.words[first..first + 2].copy_from_slice(&encode(value));
        }
    }

    /// Copies a value with everything in it. References still lead to the same
    /// thing.
    pub fn copy(&mut self, value: Value, depth: u32) -> Result<Value, Problem> {
        let (Value::Text(old) | Value::Buffer(old) | Value::Package(old)) = value else {
            return Ok(value);
        };
        let length = self.length(old);
        if let Value::Package(_) = value {
            if depth == 0 {
                return Err(Problem::TooDeep);
            }
            let new = self.new_package(length)?;
            for place in 0..length {
                let element = self.element(old, place).unwrap_or(Value::Nothing);
                let element = self.copy(element, depth - 1)?;
                self.set_element(new, place, element);
            }
            return Ok(Value::Package(new));
        }
        let new = self.new_bytes(length)?;
        let from = old as usize + HEADER;
        let words = from..from + length.div_ceil(8);
        self.words.copy_within(words, new as usize + HEADER);
        Ok(match value {
            Value::Text(_) => Value::Text(new),
            _ => Value::Buffer(new),
        })
    }

    /// Changes to the other half. `rescue` has to get every value that is still in
    /// use after this, and then comes `finish_move`.
    pub fn start_move(&mut self) {
        self.start = if self.start == 0 { self.half() } else { 0 };
        self.next = self.start + 1;
    }

    /// Moves what a value leads to, and returns the value with its new place.
    pub fn rescue(&mut self, value: Value) -> Value {
        match value {
            Value::Text(block) => Value::Text(self.rescue_block(block)),
            Value::Buffer(block) => Value::Buffer(self.rescue_block(block)),
            Value::Package(block) => Value::Package(self.rescue_block(block)),
            Value::Element(block, place) => Value::Element(self.rescue_block(block), place),
            _ => value,
        }
    }

    pub fn rescue_block(&mut self, old: Block) -> Block {
        let from = old as usize;
        let moved = self.words[from + 1];
        if moved != 0 {
            return moved as Block;
        }
        let size = HEADER + self.size(from);
        let new = self.next;
        // Everything did fit into the other half, which is just as big.
        self.words.copy_within(from..from + size, new);
        self.words[from + 1] = new as u64;
        self.next += size;
        new as Block
    }

    fn size(&self, block: usize) -> usize {
        let header = self.words[block];
        let length = header as u32 as usize;
        if header & IS_PACKAGE != 0 {
            length * WORDS_PER_VALUE
        } else {
            length.div_ceil(8)
        }
    }

    /// Moves everything that is inside of the packages that moved.
    pub fn finish_move(&mut self) {
        let mut block = self.start + 1;
        while block < self.next {
            if self.words[block] & IS_PACKAGE != 0 {
                for place in 0..self.length(block as Block) {
                    let element = self.element(block as Block, place);
                    let element = self.rescue(element.unwrap_or(Value::Nothing));
                    self.set_element(block as Block, place, element);
                }
            }
            block += HEADER + self.size(block);
        }
    }
}

fn encode(value: Value) -> [u64; 2] {
    let pack = |kind: u64, first: u32, second: u64| [kind | u64::from(first) << 32, second];
    match value {
        Value::Nothing => pack(0, 0, 0),
        Value::Integer(number) => pack(1, 0, number),
        Value::Text(block) => pack(2, block, 0),
        Value::Buffer(block) => pack(3, block, 0),
        Value::Package(block) => pack(4, block, 0),
        Value::Node(id) => pack(5, id, 0),
        Value::Element(block, place) => pack(6, block, place.into()),
        Value::Slot(place) => pack(7, place, 0),
        Value::Path(at, scope) => pack(8, at, scope.into()),
    }
}

fn decode([first, second]: [u64; 2]) -> Value {
    let block = (first >> 32) as u32;
    match first as u32 {
        1 => Value::Integer(second),
        2 => Value::Text(block),
        3 => Value::Buffer(block),
        4 => Value::Package(block),
        5 => Value::Node(block),
        6 => Value::Element(block, second as u32),
        7 => Value::Slot(block),
        8 => Value::Path(block, second as u32),
        _ => Value::Nothing,
    }
}

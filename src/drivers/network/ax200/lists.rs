//! The lists that the driver and the card share: one with memory for what comes
//! in, and one for each queue with things to send.

use super::messages::{GENERAL, Kind};
use crate::drivers::pci::SharedMemory;

const RECEIVE_COUNT: usize = 512;
const BUFFER_SIZE: usize = 4096;
/// Buffers come in blocks, because finding a big one could fail.
const BLOCK: usize = 16;
/// Every message in a buffer starts at a multiple of this.
const DISTANCE: usize = 64;

/// What the card sent. The content stays in the list.
#[derive(Clone, Copy)]
pub struct Message {
    pub kind: Kind,
    /// Answers have the numbers that the question had.
    pub index: u8,
    queue: u8,
    was_refused: bool,
    buffer: usize,
    offset: usize,
    pub length: usize,
}

impl Message {
    /// The queue of the question, unless the card sent this by itself.
    pub fn answers(&self) -> Option<u8> {
        const BY_ITSELF: u8 = 1 << 7;
        (self.queue & BY_ITSELF == 0).then_some(self.queue)
    }

    pub fn was_refused(&self) -> bool {
        self.was_refused
    }
}

pub struct ReceiveList {
    buffers: [SharedMemory; RECEIVE_COUNT / BLOCK],
    /// Says which buffers are free, and which ones are filled.
    free: SharedMemory,
    used: SharedMemory,
    /// The card counts here how many buffers it has filled.
    state: SharedMemory,
    /// The buffer that comes next, and where the next message in it is.
    next: usize,
    place: usize,
}

impl ReceiveList {
    pub fn new() -> Result<Self, &'static str> {
        let mut buffers = [const { None }; RECEIVE_COUNT / BLOCK];
        for buffer in &mut buffers {
            *buffer = Some(SharedMemory::new_block(BLOCK * BUFFER_SIZE)?);
        }
        Ok(Self {
            buffers: buffers.map(|buffer| buffer.expect("all of them were just filled")),
            free: SharedMemory::new(false)?,
            used: SharedMemory::new(false)?,
            state: SharedMemory::new(false)?,
            next: 0,
            place: 0,
        })
    }

    /// Where the three parts of the list are.
    pub fn addresses(&self) -> [u64; 3] {
        [&self.free, &self.used, &self.state].map(SharedMemory::address)
    }

    /// Starts over. The card must not use the list.
    pub fn clear(&mut self) {
        self.used.clear();
        self.state.clear();
        (self.next, self.place) = (0, 0);
        self.offer_all();
    }

    /// Lets the card have all buffers.
    pub fn offer_all(&self) {
        for number in 0..RECEIVE_COUNT {
            let start = self.buffers[number / BLOCK].address();
            let address = start + (number % BLOCK * BUFFER_SIZE) as u64;
            self.free.write(number * 8, address | number as u64);
        }
    }

    /// How far the card can use the free ones again. It wants a multiple of 8.
    pub fn offered(&self) -> u32 {
        (((self.next + RECEIVE_COUNT - 1) % RECEIVE_COUNT) & !7) as u32
    }

    fn memory(&self, buffer: usize, offset: usize) -> (&SharedMemory, usize) {
        let block = &self.buffers[buffer / BLOCK];
        (block, buffer % BLOCK * BUFFER_SIZE + offset)
    }

    /// Returns the next message. The one before that is gone after this.
    pub fn next(&mut self) -> Option<Message> {
        loop {
            let filled = usize::from(self.state.read::<u16>(0)) % RECEIVE_COUNT;
            if self.next == filled {
                return None;
            }
            if let Some(message) = self.message_here() {
                let end = message.offset + message.length;
                self.place = end.next_multiple_of(DISTANCE);
                return Some(message);
            }
            self.next = (self.next + 1) % RECEIVE_COUNT;
            self.place = 0;
        }
    }

    fn message_here(&self) -> Option<Message> {
        const LENGTH: u32 = 0x3FFF;
        const END: u32 = 0x5555_0000;
        const REFUSED: u8 = 1 << 6;
        const START: usize = 8;

        let content = self.place + START;
        if content > BUFFER_SIZE {
            return None;
        }
        let (memory, offset) = self.memory(self.next, self.place);
        let size: u32 = memory.read(offset);
        let [code, group, index, queue] = memory.read(offset + 4);
        // The length counts the four bytes before the content as well.
        let length = ((size & LENGTH) as usize).checked_sub(4)?;
        let is_nothing = code == 0 && index == 0 && queue & 0x7F == 0;
        if size == END || is_nothing || content + length > BUFFER_SIZE {
            return None;
        }
        let was_refused = group & REFUSED != 0;
        let group = match group & !REFUSED {
            0 => GENERAL,
            group => group,
        };
        Some(Message {
            kind: (group, code),
            index,
            queue,
            was_refused,
            buffer: self.next,
            offset: content,
            length,
        })
    }

    /// Reads a number out of a message, or zero if it is not that long.
    pub fn number(&self, message: &Message, offset: usize) -> u32 {
        let mut bytes = [0; 4];
        self.copy(message, offset, &mut bytes);
        u32::from_le_bytes(bytes)
    }

    /// Copies a part of a message, and returns how much of it there was.
    pub fn copy(&self, message: &Message, offset: usize, buffer: &mut [u8]) -> usize {
        let count = message.length.saturating_sub(offset).min(buffer.len());
        let (memory, start) = self.memory(message.buffer, message.offset + offset);
        if count > 0 {
            memory.read_bytes(start, &mut buffer[..count]);
        }
        count
    }
}

pub const SEND_COUNT: usize = 256;
const ENTRY_SIZE: usize = 256;
/// The first part of everything has this size. The card copies it at once.
pub const FIRST_PART: usize = 20;

pub struct SendList {
    entries: SharedMemory,
    /// The number of the next entry.
    pub next: usize,
}

impl SendList {
    pub fn new() -> Result<Self, &'static str> {
        Ok(Self {
            entries: SharedMemory::new_block(SEND_COUNT * ENTRY_SIZE)?,
            next: 0,
        })
    }

    pub fn address(&self) -> u64 {
        self.entries.address()
    }

    /// Starts over. The card must not use the list.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.next = 0;
    }

    /// Adds something that is in memory in several parts, each with an address
    /// and a length.
    pub fn add(&mut self, parts: &[(u64, usize)]) {
        let start = self.next * ENTRY_SIZE;
        for (number, (address, length)) in parts.iter().enumerate() {
            let place = start + 2 + number * 10;
            let length = *length as u16;
            self.entries.write_bytes(place, &length.to_le_bytes());
            self.entries.write_bytes(place + 2, &address.to_le_bytes());
        }
        self.entries.write(start, parts.len() as u16);
        self.next = (self.next + 1) % SEND_COUNT;
    }
}

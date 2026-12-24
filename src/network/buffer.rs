//! Memory for data that waits to be sent, or to be read.

use crate::abi::Error;
use crate::drivers::pci::SharedPage;
use crate::memory::frames::FRAME_SIZE;

const PAGES: usize = 16;
const PAGE: usize = FRAME_SIZE as usize;
pub const CAPACITY: usize = PAGES * PAGE;

/// Data comes out in the order in which it went in. It starts over at the front
/// once it reaches the end.
pub struct Buffer {
    pages: [Option<SharedPage>; PAGES],
    start: usize,
    length: usize,
}

impl Buffer {
    pub fn new() -> Result<Self, Error> {
        let mut buffer = Self {
            pages: [const { None }; PAGES],
            start: 0,
            length: 0,
        };
        for page in &mut buffer.pages {
            *page = Some(SharedPage::new(true).map_err(|_| Error::OutOfMemory)?);
        }
        Ok(buffer)
    }

    pub fn len(&self) -> usize {
        self.length
    }

    pub fn free(&self) -> usize {
        CAPACITY - self.length
    }

    /// Calls `action` with a page, an offset in it, and a part of the range, for
    /// each page that a range is in.
    fn visit(
        &self,
        offset: usize,
        length: usize,
        mut action: impl FnMut(&SharedPage, usize, core::ops::Range<usize>),
    ) {
        assert!(offset + length <= CAPACITY);
        let mut done = 0;
        while done < length {
            let at = (self.start + offset + done) % CAPACITY;
            let part = (PAGE - at % PAGE).min(length - done);
            if let Some(page) = &self.pages[at / PAGE] {
                action(page, at % PAGE, done..done + part);
            }
            done += part;
        }
    }

    /// Writes somewhere after the start, without adding it yet.
    pub fn write_at(&mut self, offset: usize, data: &[u8]) {
        self.visit(offset, data.len(), |page, at, part| {
            page.write_bytes(at, &data[part]);
        });
    }

    /// Adds what is there already, because `write_at` put it there.
    pub fn extend(&mut self, length: usize) {
        assert!(length <= self.free());
        self.length += length;
    }

    /// Adds as much as fits, and returns how much that was.
    pub fn add(&mut self, data: &[u8]) -> usize {
        let count = data.len().min(self.free());
        self.write_at(self.length, &data[..count]);
        self.extend(count);
        count
    }

    /// Reads without taking anything out. All of it has to be there.
    pub fn read_at(&self, offset: usize, data: &mut [u8]) {
        assert!(offset + data.len() <= self.length);
        self.visit(offset, data.len(), |page, at, part| {
            page.read_bytes(at, &mut data[part]);
        });
    }

    pub fn remove(&mut self, length: usize) {
        assert!(length <= self.length);
        self.start = (self.start + length) % CAPACITY;
        self.length -= length;
    }

    /// Takes as much out as fits, and returns how much that was.
    pub fn take(&mut self, data: &mut [u8]) -> usize {
        let count = data.len().min(self.length);
        self.read_at(0, &mut data[..count]);
        self.remove(count);
        count
    }
}

impl Buffer {
    /// Gives the memory back. After this, nothing can go in any more.
    pub fn release(&mut self) {
        self.start = 0;
        self.length = 0;
        for page in self.pages.iter_mut().filter_map(Option::take) {
            // SAFETY: no device has ever seen it.
            unsafe { page.free() };
        }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        self.release();
    }
}

pub fn self_test() {
    let mut buffer = Buffer::new().expect("there is memory");
    let mut data = [0u8; 1000];
    let mut next = 0u32;
    let mut expected = 0u32;
    // Goes around a few times, with parts of different sizes.
    for round in 0..500 {
        let size = 300 + round % 700;
        for byte in &mut data[..size] {
            *byte = (next % 251) as u8;
            next += 1;
        }
        assert_eq!(buffer.add(&data[..size]), size);
        let count = buffer.take(&mut data[..size - 10]);
        for &byte in &data[..count] {
            assert_eq!(u32::from(byte), expected % 251);
            expected += 1;
        }
    }
    assert_eq!(buffer.len() as u32, next - expected);
    while buffer.add(&data) > 0 {}
    assert_eq!((buffer.len(), buffer.free()), (CAPACITY, 0));
}

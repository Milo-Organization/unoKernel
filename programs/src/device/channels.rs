//! Connections between programs on this device, and memory that they share.

use crate::interface::screen::Wait;
use crate::{Error, PAGE_SIZE, abi, call, call_with_text};

fn close(number: u64) {
    // SAFETY: this takes no addresses.
    let _ = unsafe { call(abi::CLOSE, [number, 0, 0, 0]) };
}

/// One end of a connection between two programs. What one end sends arrives at the
/// other end in the same order, but not in the same pieces. It ends when either end
/// gets dropped, and what was sent before that still arrives.
#[derive(Debug, PartialEq, Eq)]
pub struct Channel(u64);

impl Channel {
    /// Makes both ends. One of them can go to another program with
    /// `Program::start_in`.
    pub fn pair() -> Result<(Self, Self), Error> {
        // SAFETY: this takes no addresses.
        let first = unsafe { call(abi::MAKE_CHANNEL, [0; 4]) }?;
        Ok((Self(first), Self(first + 1)))
    }

    /// Connects to the program that offers something with this name.
    pub fn join(name: &str) -> Result<Self, Error> {
        call_with_text(abi::JOIN, name, 0, 0).map(Self)
    }

    pub fn number(&self) -> u64 {
        self.0
    }

    /// Returns when all of the data is on its way. If the other end does not read
    /// what is there already, that can take forever.
    pub fn send(&self, mut data: &[u8]) -> Result<(), Error> {
        while !data.is_empty() {
            let arguments = [self.0, data.as_ptr() as u64, data.len() as u64, 0];
            // SAFETY: the kernel only reads the data.
            let count = unsafe { call(abi::SEND, arguments) }?;
            data = data.get(count as usize..).unwrap_or(&[]);
        }
        Ok(())
    }

    /// Sends all of the data without waiting. If there is not enough room for it,
    /// this fails with `TimedOut`, and none of it is sent. There can be up to
    /// 4096 bytes.
    pub fn send_now(&self, data: &[u8]) -> Result<(), Error> {
        let arguments = [self.0, data.as_ptr() as u64, data.len() as u64, 1];
        // SAFETY: the kernel only reads the data.
        unsafe { call(abi::SEND, arguments) }.map(|_| ())
    }

    /// Waits until there is some data, but not longer than a number of
    /// milliseconds. Returns how much there was. Zero means that the other end is
    /// gone.
    pub fn receive(&self, buffer: &mut [u8], timeout: u64) -> Result<usize, Error> {
        let address = buffer.as_mut_ptr() as u64;
        let arguments = [self.0, address, buffer.len() as u64, timeout];
        // SAFETY: the buffer has this length.
        unsafe { call(abi::RECEIVE, arguments) }.map(|count| count as usize)
    }

    /// Fills the whole buffer, however long that takes.
    pub fn receive_all(&self, mut buffer: &mut [u8]) -> Result<(), Error> {
        while !buffer.is_empty() {
            let count = self.receive(buffer, abi::FOREVER)?;
            if count == 0 {
                return Err(Error::Disconnected);
            }
            buffer = &mut buffer[count..];
        }
        Ok(())
    }

    /// Stops the program that uses the other end as its screen and keyboard.
    pub fn stop_program(&self) -> Result<(), Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::STOP_IN, [self.0, 0, 0, 0]) }.map(|_| ())
    }

    /// Stops the program that the one at the other end waits for. Fails with
    /// `NotFound` if there is none.
    pub fn stop_inner_program(&self) -> Result<(), Error> {
        // SAFETY: as above.
        unsafe { call(abi::STOP_IN, [self.0, 1, 0, 0]) }.map(|_| ())
    }

    /// For `Wait::any`, to find out when there is something to receive.
    pub fn input(&self) -> Wait<'_> {
        Wait::new(abi::Source::CONNECTION, self.0)
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        close(self.0);
    }
}

/// Lets other programs connect to this one with a name.
#[derive(Debug, PartialEq, Eq)]
pub struct Offer(u64);

impl Offer {
    pub fn new(name: &str) -> Result<Self, Error> {
        call_with_text(abi::OFFER, name, 0, 0).map(Self)
    }

    /// Waits until another program connects, but not longer than a number of
    /// milliseconds.
    pub fn accept(&self, timeout: u64) -> Result<Channel, Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::ACCEPT, [self.0, timeout, 0, 0]) }.map(Channel)
    }

    /// For `Wait::any`, to find out when there is something to accept.
    pub fn input(&self) -> Wait<'_> {
        Wait::new(abi::Source::CONNECTION, self.0)
    }
}

impl Drop for Offer {
    fn drop(&mut self) {
        close(self.0);
    }
}

/// Memory that several programs can use at once.
#[derive(Debug)]
pub struct SharedMemory {
    address: *mut u8,
    pages: usize,
    secret: u64,
}

// SAFETY: it is there for all threads of the program.
unsafe impl Send for SharedMemory {}
unsafe impl Sync for SharedMemory {}

impl SharedMemory {
    /// Makes new memory, filled with zeros.
    pub fn new(pages: usize) -> Result<Self, Error> {
        let mut secret = 0u64;
        let arguments = [pages as u64, &raw mut secret as u64, 0, 0];
        // SAFETY: the kernel puts a number there.
        let address = unsafe { call(abi::SHARE, arguments) }?;
        Ok(Self {
            address: address as *mut u8,
            pages,
            secret,
        })
    }

    /// Adds memory from another program, which has to pass on the secret number.
    pub fn attach(secret: u64) -> Result<Self, Error> {
        let mut pages = 0u64;
        // SAFETY: as above.
        let address = unsafe { call(abi::ATTACH, [secret, &raw mut pages as u64, 0, 0]) }?;
        Ok(Self {
            address: address as *mut u8,
            pages: pages as usize,
            secret,
        })
    }

    /// Whoever knows this number can use the memory.
    pub fn secret(&self) -> u64 {
        self.secret
    }

    /// The size in bytes.
    pub fn len(&self) -> usize {
        self.pages * PAGE_SIZE
    }

    pub fn is_empty(&self) -> bool {
        self.pages == 0
    }

    /// Others can read and write here at any time, so use this with care. It is
    /// valid until this gets dropped.
    pub fn as_ptr(&self) -> *mut u8 {
        self.address
    }
}

impl Drop for SharedMemory {
    fn drop(&mut self) {
        // SAFETY: nothing uses it any more.
        let _ = unsafe { call(abi::DETACH, [self.address as u64, 0, 0, 0]) };
    }
}

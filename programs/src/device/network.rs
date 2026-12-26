//! Other devices: finding them, and connections and messages to them.

use crate::interface::screen::Wait;
use crate::{Error, abi, call, call_with_text};
pub use core::net::Ipv4Addr;

/// Asks another device for an answer. Returns how long it took, in
/// microseconds. The longest time to wait is in milliseconds.
pub fn ping(address: Ipv4Addr, timeout: u64) -> Result<u64, Error> {
    // SAFETY: this takes no addresses of memory.
    unsafe { call(abi::PING, [address.to_bits().into(), timeout, 0, 0]) }
}

/// Finds the address of a name. Addresses written as text work as well.
pub fn look_up(name: &str) -> Result<Ipv4Addr, Error> {
    call_with_text(abi::LOOK_UP, name, 0, 0).map(|address| (address as u32).into())
}

/// The address of this device.
pub fn own_address() -> Result<Ipv4Addr, Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::OWN_ADDRESS, [0; 4]) }.map(|address| (address as u32).into())
}

/// Packets for certain addresses that come to this program instead of a network
/// card. They end when it gets dropped. Opening one takes root.
#[derive(Debug, PartialEq, Eq)]
pub struct Tunnel(u64);

impl Tunnel {
    /// This device has the address, and all others have the first `length` bits of
    /// it in common. The name server is in there as well, and gets asked for names
    /// that end with a dot and `names`, or that have no dot.
    pub fn new(
        address: Ipv4Addr,
        length: u32,
        name_server: Ipv4Addr,
        names: &str,
    ) -> Result<Self, Error> {
        let mut info = abi::TunnelInfo {
            address: address.to_bits(),
            length,
            name_server: name_server.to_bits(),
            names_length: names.len() as u32,
            names: [0; 64],
        };
        let place = info.names.get_mut(..names.len()).ok_or(Error::BadName)?;
        place.copy_from_slice(names.as_bytes());
        // SAFETY: the kernel only reads this.
        unsafe { call(abi::OPEN_TUNNEL, [&raw const info as u64, 0, 0, 0]) }.map(Self)
    }

    /// Brings an IPv4 packet to this device, as if a network card had got it.
    pub fn bring(&self, packet: &[u8]) -> Result<(), Error> {
        let arguments = [self.0, 0, packet.as_ptr() as u64, packet.len() as u64];
        // SAFETY: the kernel only reads the packet.
        unsafe { call(abi::SEND_MESSAGE, arguments) }.map(|_| ())
    }

    /// Waits for an IPv4 packet that this device sends, but not longer than a
    /// number of milliseconds, and returns its length. The buffer should have room
    /// for `abi::MAX_MESSAGE` bytes.
    pub fn take(&self, buffer: &mut [u8], timeout: u64) -> Result<usize, Error> {
        let address = buffer.as_mut_ptr() as u64;
        let arguments = [self.0, address, buffer.len() as u64, timeout];
        // SAFETY: the buffer has this length.
        let code = unsafe { call(abi::RECEIVE_MESSAGE, arguments) }?;
        Ok((code >> 48) as usize)
    }

    /// For `Wait::any`, to find out when there is a packet.
    pub fn input(&self) -> Wait<'_> {
        Wait::new(abi::Source::CONNECTION, self.0)
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        close(self.0);
    }
}

/// An address, and a port there.
pub type Place = (Ipv4Addr, u16);

fn to_code((address, port): Place) -> u64 {
    u64::from(address.to_bits()) << 16 | u64::from(port)
}

fn from_code(code: u64) -> Place {
    (((code >> 16) as u32).into(), code as u16)
}

fn close(number: u64) {
    // SAFETY: this takes no addresses.
    let _ = unsafe { call(abi::CLOSE, [number, 0, 0, 0]) };
}

/// A connection to a program on another device, or on this one. Everything
/// arrives in the right order, or not at all. It ends when it gets dropped,
/// and what was sent before that still arrives.
#[derive(Debug, PartialEq, Eq)]
pub struct Connection(u64);

impl Connection {
    /// For `Wait::any`, to find out when there is something to receive.
    pub fn input(&self) -> Wait<'_> {
        Wait::new(abi::Source::CONNECTION, self.0)
    }

    /// The longest time to wait is in milliseconds.
    pub fn new((address, port): Place, timeout: u64) -> Result<Self, Error> {
        let arguments = [address.to_bits().into(), port.into(), timeout, 0];
        // SAFETY: this takes no addresses of memory.
        unsafe { call(abi::CONNECT, arguments) }.map(Self)
    }

    /// Returns when all of the data is on its way.
    pub fn send(&self, mut data: &[u8]) -> Result<(), Error> {
        while !data.is_empty() {
            let arguments = [self.0, data.as_ptr() as u64, data.len() as u64, 0];
            // SAFETY: the kernel only reads the data.
            let count = unsafe { call(abi::SEND, arguments) }?;
            data = data.get(count as usize..).unwrap_or(&[]);
        }
        Ok(())
    }

    /// Waits until there is some data, but not longer than a number of
    /// milliseconds. Returns how much there was. Zero means that the other
    /// end has nothing more to send.
    pub fn receive(&self, buffer: &mut [u8], timeout: u64) -> Result<usize, Error> {
        let address = buffer.as_mut_ptr() as u64;
        let arguments = [self.0, address, buffer.len() as u64, timeout];
        // SAFETY: the buffer has this length.
        unsafe { call(abi::RECEIVE, arguments) }.map(|count| count as usize)
    }

    pub fn other_end(&self) -> Result<Place, Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::OTHER_END, [self.0, 0, 0, 0]) }.map(from_code)
    }
}

impl core::fmt::Write for &Connection {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        self.send(text.as_bytes()).map_err(|_| core::fmt::Error)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        close(self.0);
    }
}

/// Lets other devices connect to a port of this one.
#[derive(Debug, PartialEq, Eq)]
pub struct Listener(u64);

impl Listener {
    pub fn new(port: u16) -> Result<Self, Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::LISTEN, [port.into(), 0, 0, 0]) }.map(Self)
    }

    /// Waits until someone connects, but not longer than a number of
    /// milliseconds.
    pub fn accept(&self, timeout: u64) -> Result<Connection, Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::ACCEPT, [self.0, timeout, 0, 0]) }.map(Connection)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        close(self.0);
    }
}

/// Sends and receives single messages with the protocol UDP. They can get
/// lost, or arrive in a different order.
#[derive(Debug, PartialEq, Eq)]
pub struct Port {
    id: u64,
    number: u16,
}

impl Port {
    /// Opens a port, or any that is free for 0.
    pub fn new(number: u16) -> Result<Self, Error> {
        // SAFETY: this takes no addresses.
        let code = unsafe { call(abi::OPEN_PORT, [number.into(), 0, 0, 0]) }?;
        Ok(Self {
            id: code >> 16,
            number: code as u16,
        })
    }

    pub fn number(&self) -> u16 {
        self.number
    }

    /// For `Wait::any`, to find out when there is a message.
    pub fn input(&self) -> Wait<'_> {
        Wait::new(abi::Source::CONNECTION, self.id)
    }

    /// The message can have up to `abi::MAX_MESSAGE` bytes.
    pub fn send(&self, to: Place, message: &[u8]) -> Result<(), Error> {
        let address = message.as_ptr() as u64;
        let arguments = [self.id, to_code(to), address, message.len() as u64];
        // SAFETY: the kernel only reads the message.
        unsafe { call(abi::SEND_MESSAGE, arguments) }.map(|_| ())
    }

    /// Waits for a message, but not longer than a number of milliseconds.
    /// Returns its length and where it came from. What does not fit into the
    /// buffer is lost.
    pub fn receive(&self, buffer: &mut [u8], timeout: u64) -> Result<(usize, Place), Error> {
        let address = buffer.as_mut_ptr() as u64;
        let arguments = [self.id, address, buffer.len() as u64, timeout];
        // SAFETY: the buffer has this length.
        let code = unsafe { call(abi::RECEIVE_MESSAGE, arguments) }?;
        Ok(((code >> 48) as usize, from_code(code)))
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        close(self.id);
    }
}

//! How Wi-Fi packets are put together, from the standard IEEE 802.11. Numbers in
//! them have the smallest byte first.

use crate::drivers::network::{HardwareAddress, RADIO_CAPACITY};

pub const EVERYONE: HardwareAddress = [0xFF; 6];
/// The longest packet, with everything that Wi-Fi adds.
pub const CAPACITY: usize = RADIO_CAPACITY;
pub const HEADER: usize = 24;

// The first byte of a packet.
pub const JOIN: u8 = 0x00;
pub const JOIN_ANSWER: u8 = 0x10;
pub const BEACON: u8 = 0x80;
pub const LEAVE: u8 = 0xA0;
pub const PROVE: u8 = 0xB0;
pub const REJECT: u8 = 0xC0;
pub const DATA: u8 = 0x08;
/// Data with a priority, which has two more bytes in the header.
pub const DATA_WITH_PRIORITY: u8 = 0x88;

// Flags in the second byte.
pub const TO_NETWORK: u8 = 1 << 0;
pub const FROM_NETWORK: u8 = 1 << 1;
const HAS_MORE_PARTS: u8 = 1 << 2;
const IS_REPEATED: u8 = 1 << 3;
pub const IS_ENCRYPTED: u8 = 1 << 6;

// What the rest of a management packet is made of.
pub const NAME: u8 = 0;
pub const RATES: u8 = 1;
pub const CHANNEL: u8 = 3;
pub const SECURITY: u8 = 48;
pub const MORE_RATES: u8 = 50;
pub const WIDE_CHANNEL: u8 = 61;

/// Comes before the kind of the content, which is the same as in Ethernet.
pub const CONTENT_START: [u8; 6] = [0xAA, 0xAA, 3, 0, 0, 0];

/// A packet that is being put together.
pub struct Frame {
    bytes: [u8; CAPACITY],
    length: usize,
}

impl Frame {
    /// The addresses are those of the receiver, the sender, and a third one that
    /// depends on the kind.
    pub fn new(kind: u8, flags: u8, addresses: [HardwareAddress; 3], number: u16) -> Self {
        let mut frame = Self {
            bytes: [0; CAPACITY],
            length: 0,
        };
        frame.add(&[kind, flags, 0, 0]);
        frame.add(addresses.as_flattened());
        // The lowest 4 bits count the parts of a packet, and we never split any.
        frame.add(&(number << 4).to_le_bytes());
        frame
    }

    /// Leaves out what does not fit.
    pub fn add(&mut self, data: &[u8]) {
        let count = data.len().min(CAPACITY - self.length);
        self.bytes[self.length..][..count].copy_from_slice(&data[..count]);
        self.length += count;
    }

    /// Adds an element, which has a kind and a length in front.
    pub fn add_element(&mut self, kind: u8, data: &[u8]) {
        self.add(&[kind, data.len() as u8]);
        self.add(data);
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.length]
    }
}

/// A packet that came in.
#[derive(Clone, Copy)]
pub struct Received<'a> {
    pub kind: u8,
    pub flags: u8,
    pub to: HardwareAddress,
    pub from: HardwareAddress,
    pub third: HardwareAddress,
    pub number: u16,
    pub priority: u8,
    pub header: &'a [u8],
    pub content: &'a [u8],
}

pub fn parse(data: &[u8]) -> Option<Received<'_>> {
    let address = |offset: usize| data.get(offset..offset + 6)?.try_into().ok();
    let (kind, flags) = (*data.first()?, *data.get(1)?);
    let number = u16::from_le_bytes(data.get(22..24)?.try_into().ok()?);
    let has_priority = kind == DATA_WITH_PRIORITY;
    let header_length = HEADER + if has_priority { 2 } else { 0 };
    // Nobody may send us packets in parts, because we never agree to that.
    if flags & HAS_MORE_PARTS != 0 || number & 0xF != 0 {
        return None;
    }
    Some(Received {
        kind,
        flags,
        to: address(4)?,
        from: address(10)?,
        third: address(16)?,
        number,
        priority: if has_priority { data.get(24)? & 0xF } else { 0 },
        header: data.get(..header_length)?,
        content: data.get(header_length..)?,
    })
}

impl Received<'_> {
    pub fn is_repeated(&self) -> bool {
        self.flags & IS_REPEATED != 0
    }

    pub fn is_encrypted(&self) -> bool {
        self.flags & IS_ENCRYPTED != 0
    }

    pub fn is_data(&self) -> bool {
        matches!(self.kind, DATA | DATA_WITH_PRIORITY)
    }
}

/// Finds an element in the end of a management packet, or in a list of keys.
pub fn find_element(mut data: &[u8], wanted: impl Fn(u8, &[u8]) -> bool) -> Option<&[u8]> {
    while let [kind, length, rest @ ..] = data {
        let element = rest.get(..usize::from(*length))?;
        if wanted(*kind, element) {
            return Some(element);
        }
        data = &rest[element.len()..];
    }
    None
}

pub fn element(data: &[u8], wanted: u8) -> Option<&[u8]> {
    find_element(data, |kind, _| kind == wanted)
}

pub fn self_test() {
    let addresses = [[1; 6], [2; 6], [3; 6]];
    let mut frame = Frame::new(BEACON, 0, addresses, 5);
    frame.add_element(NAME, b"home");
    frame.add_element(CHANNEL, &[6]);
    let received = parse(frame.as_slice()).expect("it is fine");
    assert_eq!([received.to, received.from, received.third], addresses);
    assert_eq!((received.kind, received.number), (BEACON, 5 << 4));
    assert_eq!(element(received.content, CHANNEL), Some(&[6][..]));
    assert_eq!(element(received.content, SECURITY), None);
    // The end is missing.
    let content = received.content;
    assert_eq!(element(&content[..content.len() - 1], CHANNEL), None);
    for length in 0..HEADER {
        assert!(parse(&frame.as_slice()[..length]).is_none());
    }
}

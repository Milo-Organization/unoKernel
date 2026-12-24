//! How packets are put together. Numbers in them have the biggest byte first.

use crate::drivers::network::{FRAME_CAPACITY, HardwareAddress};
use core::net::Ipv4Addr;

pub const EVERYONE: HardwareAddress = [0xFF; 6];

// What is in a packet.
pub const IPV4: u16 = 0x0800;
pub const ARP: u16 = 0x0806;

// What is in an IPv4 packet.
pub const ICMP: u8 = 1;
pub const TCP: u8 = 6;
pub const UDP: u8 = 17;

const ETHERNET_HEADER: usize = 14;
const IP_HEADER: usize = 20;
const UDP_HEADER: usize = 8;

pub fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(u16::from_be_bytes(bytes.try_into().ok()?))
}

pub fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}

pub fn address_at(data: &[u8], offset: usize) -> Option<Ipv4Addr> {
    u32_at(data, offset).map(Ipv4Addr::from_bits)
}

/// The checksum of the internet protocols. It is zero for data that includes
/// its own checksum. Only the last part may have an odd length.
pub fn checksum<const N: usize>(parts: [&[u8]; N]) -> u16 {
    let mut sum = 0u64;
    for part in parts {
        for pair in part.chunks(2) {
            let low = pair.get(1).copied().unwrap_or(0);
            sum += u64::from(u16::from_be_bytes([pair[0], low]));
        }
    }
    while sum > 0xFFFF {
        sum = (sum >> 16) + (sum & 0xFFFF);
    }
    !(sum as u16)
}

/// A packet that is being put together.
pub struct Packet {
    pub bytes: [u8; FRAME_CAPACITY],
    pub length: usize,
}

impl Packet {
    pub const EMPTY: Self = Self {
        bytes: [0; FRAME_CAPACITY],
        length: 0,
    };

    pub fn new(to: HardwareAddress, from: HardwareAddress, content: u16) -> Self {
        let mut packet = Self::EMPTY;
        packet.add(&to);
        packet.add(&from);
        packet.add(&content.to_be_bytes());
        packet
    }

    /// Leaves out what does not fit.
    pub fn add(&mut self, data: &[u8]) {
        let count = data.len().min(FRAME_CAPACITY - self.length);
        self.bytes[self.length..][..count].copy_from_slice(&data[..count]);
        self.length += count;
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    pub fn set_receiver(&mut self, to: HardwareAddress) {
        self.bytes[..6].copy_from_slice(&to);
    }

    /// An IPv4 packet, without the receiver's hardware address.
    pub fn ip(
        from: (HardwareAddress, Ipv4Addr),
        to: Ipv4Addr,
        protocol: u8,
        content: &[u8],
    ) -> Self {
        const DO_NOT_SPLIT: u16 = 1 << 14;
        const MAX_STEPS: u8 = 64;

        let mut packet = Self::new(EVERYONE, from.0, IPV4);
        packet.add(&[0x45, 0]); // the version, and the length of the header
        packet.add(&((IP_HEADER + content.len()) as u16).to_be_bytes());
        packet.add(&[0, 0]);
        packet.add(&DO_NOT_SPLIT.to_be_bytes());
        packet.add(&[MAX_STEPS, protocol, 0, 0]);
        packet.add(&from.1.octets());
        packet.add(&to.octets());
        let header = &mut packet.bytes[ETHERNET_HEADER..][..IP_HEADER];
        let sum = checksum([header]);
        header[10..12].copy_from_slice(&sum.to_be_bytes());
        packet.add(content);
        packet
    }

    pub fn udp(
        from: (HardwareAddress, Ipv4Addr),
        to: Ipv4Addr,
        ports: (u16, u16),
        content: &[u8],
    ) -> Self {
        let length = ((UDP_HEADER + content.len()) as u16).to_be_bytes();
        let mut header = [0; UDP_HEADER];
        header[..2].copy_from_slice(&ports.0.to_be_bytes());
        header[2..4].copy_from_slice(&ports.1.to_be_bytes());
        header[4..6].copy_from_slice(&length);
        let start = [0, UDP, length[0], length[1]];
        let sum = checksum([&from.1.octets(), &to.octets(), &start, &header, content]);
        // Zero would mean that there is no checksum.
        let sum = if sum == 0 { u16::MAX } else { sum };
        header[6..8].copy_from_slice(&sum.to_be_bytes());
        Self::ip_with_header(from, to, UDP, &header, content)
    }

    /// The same as `ip`, for content that comes in two parts.
    pub fn ip_with_header(
        from: (HardwareAddress, Ipv4Addr),
        to: Ipv4Addr,
        protocol: u8,
        header: &[u8],
        content: &[u8],
    ) -> Self {
        let mut packet = Self::ip(from, to, protocol, header);
        packet.add(content);
        packet.fix_ip_length();
        packet
    }

    fn fix_ip_length(&mut self) {
        let length = (self.length - ETHERNET_HEADER) as u16;
        let header = &mut self.bytes[ETHERNET_HEADER..][..IP_HEADER];
        header[2..4].copy_from_slice(&length.to_be_bytes());
        header[10..12].fill(0);
        let sum = checksum([header]);
        header[10..12].copy_from_slice(&sum.to_be_bytes());
    }
}

/// An IPv4 packet that came in and is not damaged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Received<'a> {
    pub from: Ipv4Addr,
    pub to: Ipv4Addr,
    pub protocol: u8,
    pub content: &'a [u8],
}

/// Reads an IPv4 packet that starts after the Ethernet header.
pub fn parse_ip(data: &[u8]) -> Option<Received<'_>> {
    /// Everything about being a part of something bigger.
    const IS_PART: u16 = 0x3FFF;

    let start = *data.first()?;
    let header_length = usize::from(start & 0xF) * 4;
    let length = usize::from(u16_at(data, 2)?);
    let header = data.get(..header_length)?;
    if start >> 4 != 4 || header_length < IP_HEADER || checksum([header]) != 0 {
        return None;
    }
    if u16_at(data, 6)? & IS_PART != 0 {
        return None;
    }
    Some(Received {
        from: address_at(data, 12)?,
        to: address_at(data, 16)?,
        protocol: data[9],
        // Short packets have something meaningless after the end.
        content: data.get(header_length..length)?,
    })
}

/// Reads what is in a UDP packet. Returns the ports, and the rest.
pub fn parse_udp<'a>(packet: &Received<'a>) -> Option<((u16, u16), &'a [u8])> {
    let content = packet.content;
    let ports = (u16_at(content, 0)?, u16_at(content, 2)?);
    let length = u16_at(content, 4)?;
    let content = content.get(..usize::from(length))?;
    if u16_at(content, 6)? != 0 {
        let [high, low] = length.to_be_bytes();
        let start = [0, UDP, high, low];
        let (from, to) = (packet.from.octets(), packet.to.octets());
        if checksum([&from, &to, &start, content]) != 0 {
            return None;
        }
    }
    Some((ports, content.get(UDP_HEADER..)?))
}

pub fn self_test() {
    // An example from the standard, RFC 1071.
    let example = [0x00, 0x01, 0xF2, 0x03, 0xF4, 0xF5, 0xF6, 0xF7];
    assert_eq!(checksum([&example]), !0xDDF2);
    assert_eq!(checksum([&example[..2], &example[2..]]), !0xDDF2);

    let from = ([2, 0, 0, 0, 0, 1], Ipv4Addr::new(10, 0, 0, 1));
    let to = Ipv4Addr::new(10, 0, 0, 2);
    let mut packet = Packet::udp(from, to, (1234, 53), b"hello");
    packet.add(&[0; 20]); // short packets get filled up
    let data = &mut packet.bytes[ETHERNET_HEADER..packet.length];
    let received = parse_ip(data).expect("it is fine");
    assert_eq!((received.from, received.to), (from.1, to));
    let expected: Option<((u16, u16), &[u8])> = Some(((1234, 53), b"hello"));
    assert_eq!(parse_udp(&received), expected);

    // Any change gets noticed, except in what the filling is.
    for offset in 0..IP_HEADER + UDP_HEADER + 5 {
        data[offset] ^= 0x11;
        let received = parse_ip(data).and_then(|received| {
            let content = parse_udp(&received);
            content.map(|_| ())
        });
        assert_eq!(received, None, "byte {offset}");
        data[offset] ^= 0x11;
    }
    for length in 0..IP_HEADER + UDP_HEADER + 5 {
        assert_eq!(parse_ip(&data[..length]), None);
    }
}

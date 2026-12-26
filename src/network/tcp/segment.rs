//! Single segments: reading and writing them.

use crate::drivers::network::HardwareAddress;
use crate::network::packet::{Packet, Received, TCP, checksum, u16_at, u32_at};
use core::net::Ipv4Addr;

pub(super) const HEADER: usize = 20;

// Flags.
pub(super) const END: u8 = 1 << 0;

pub(super) const START: u8 = 1 << 1;

pub(super) const RESET: u8 = 1 << 2;

pub(super) const PUSH: u8 = 1 << 3;

pub(super) const CONFIRM: u8 = 1 << 4;

/// What is in a packet, without the addresses.
#[derive(Clone, Copy, Debug)]
pub struct Segment<'a> {
    pub ports: (u16, u16),
    /// The number of the first byte.
    pub(super) number: u32,
    /// The number of the byte that the sender wants next.
    pub(super) confirmed: u32,
    pub(super) flags: u8,
    /// How much room the sender has.
    pub(super) room: u16,
    /// The largest packet that the sender can receive.
    pub(super) largest: Option<u16>,
    pub(super) data: &'a [u8],
}

/// Reads a packet, unless it is damaged.
pub fn parse<'a>(packet: &Received<'a>) -> Option<Segment<'a>> {
    let content = packet.content;
    let [high, low] = u16::try_from(content.len()).ok()?.to_be_bytes();
    let start = [0, TCP, high, low];
    let (from, to) = (packet.from.octets(), packet.to.octets());
    if checksum([&from, &to, &start, content]) != 0 {
        return None;
    }
    let header_length = usize::from(*content.get(12)? >> 4) * 4;
    let mut options = content.get(HEADER..header_length)?;
    let mut largest = None;
    while let [kind, rest @ ..] = options {
        options = match (kind, rest) {
            (0, _) => break,
            (1, rest) => rest,
            (_, [length, ..]) => {
                if (*kind, *length) == (2, 4) {
                    largest = u16_at(rest, 1);
                }
                options.get(usize::from(*length).max(2)..)?
            }
            _ => break,
        };
    }
    Some(Segment {
        ports: (u16_at(content, 0)?, u16_at(content, 2)?),
        number: u32_at(content, 4)?,
        confirmed: u32_at(content, 8)?,
        flags: *content.get(13)?,
        room: u16_at(content, 14)?,
        largest,
        data: &content[header_length..],
    })
}

/// How far a number is behind another one. They start over at zero, so half of
/// all numbers count as being before.
pub(super) fn distance(from: u32, to: u32) -> i32 {
    to.wrapping_sub(from) as i32
}

impl Segment<'_> {
    /// Is it the first packet of a new connection?
    pub fn is_start(&self) -> bool {
        self.flags & (START | CONFIRM | RESET) == START
    }

    /// How many numbers it takes up. The start and the end have one as well.
    pub(super) fn length(&self) -> u32 {
        let marks = (self.flags & START != 0) as u32 + (self.flags & END != 0) as u32;
        self.data.len() as u32 + marks
    }

    /// Tells the sender that there is no such connection.
    pub fn refusal(&self) -> Option<Segment<'static>> {
        let (number, confirmed, flags) = if self.flags & CONFIRM != 0 {
            (self.confirmed, 0, RESET)
        } else {
            let end = self.number.wrapping_add(self.length());
            (0, end, RESET | CONFIRM)
        };
        (self.flags & RESET == 0).then_some(Segment {
            ports: (self.ports.1, self.ports.0),
            number,
            confirmed,
            flags,
            room: 0,
            largest: None,
            data: &[],
        })
    }

    pub fn to_packet(self, from: (HardwareAddress, Ipv4Addr), to: Ipv4Addr) -> Packet {
        let mut header = [0; HEADER + 4];
        header[..2].copy_from_slice(&self.ports.0.to_be_bytes());
        header[2..4].copy_from_slice(&self.ports.1.to_be_bytes());
        header[4..8].copy_from_slice(&self.number.to_be_bytes());
        header[8..12].copy_from_slice(&self.confirmed.to_be_bytes());
        header[13] = self.flags;
        header[14..16].copy_from_slice(&self.room.to_be_bytes());
        let mut length = HEADER;
        if let Some(largest) = self.largest {
            header[20..22].copy_from_slice(&[2, 4]);
            header[22..24].copy_from_slice(&largest.to_be_bytes());
            length += 4;
        }
        header[12] = ((length / 4) << 4) as u8;
        let header = &mut header[..length];
        let [high, low] = ((length + self.data.len()) as u16).to_be_bytes();
        let start = [0, TCP, high, low];
        let sum = checksum([&from.1.octets(), &to.octets(), &start, header, self.data]);
        header[16..18].copy_from_slice(&sum.to_be_bytes());
        Packet::ip_with_header(from, to, TCP, header, self.data)
    }
}

//! Asks the network for an address, with the protocol that is called DHCP.

use super::packet::{address_at, u32_at};
use crate::drivers::network::HardwareAddress;
use core::net::Ipv4Addr;

/// The ports of the device and the server.
pub const PORTS: (u16, u16) = (68, 67);

/// Marks the start of the options.
const MARK: [u8; 4] = [99, 130, 83, 99];
const OPTIONS: usize = 236;

// Options.
const MASK: u8 = 1;
const ROUTER: u8 = 3;
const NAME_SERVER: u8 = 6;
const WANTED_ADDRESS: u8 = 50;
const LEASE_TIME: u8 = 51;
const KIND: u8 = 53;
const SERVER: u8 = 54;
const WANTED_OPTIONS: u8 = 55;
const END: u8 = 255;

// Kinds of messages.
const DISCOVER: u8 = 1;
const OFFER: u8 = 2;
const REQUEST: u8 = 3;
const ACCEPTED: u8 = 5;
const REFUSED: u8 = 6;

/// What the network lets us use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lease {
    pub address: Ipv4Addr,
    pub mask: Ipv4Addr,
    pub router: Option<Ipv4Addr>,
    pub name_servers: [Option<Ipv4Addr>; 2],
    pub server: Ipv4Addr,
    /// How long, in seconds.
    pub time: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Offer(Lease),
    Accepted(Lease),
    Refused,
}

/// A message to the server, without the headers around it.
pub struct Message {
    bytes: [u8; 300],
    length: usize,
}

impl Message {
    /// Asks for an offer, or accepts one. When the time of a lease is nearly
    /// over, accepting it again makes it last longer.
    pub fn new(number: u32, address: HardwareAddress, offer: Option<&Lease>) -> Self {
        const FROM_DEVICE: u8 = 1;
        const ETHERNET: u8 = 1;
        /// The device has no address yet, so answers have to go to everyone.
        const TO_EVERYONE: u8 = 0x80;

        let mut message = Self {
            bytes: [0; 300],
            length: OPTIONS,
        };
        message.bytes[..3].copy_from_slice(&[FROM_DEVICE, ETHERNET, 6]);
        message.bytes[4..8].copy_from_slice(&number.to_be_bytes());
        message.bytes[10] = TO_EVERYONE;
        message.bytes[28..34].copy_from_slice(&address);
        message.add(&MARK);
        message.add(&[KIND, 1, if offer.is_some() { REQUEST } else { DISCOVER }]);
        if let Some(offer) = offer {
            message.add(&[WANTED_ADDRESS, 4]);
            message.add(&offer.address.octets());
            message.add(&[SERVER, 4]);
            message.add(&offer.server.octets());
        }
        message.add(&[WANTED_OPTIONS, 4, MASK, ROUTER, NAME_SERVER, LEASE_TIME]);
        message.add(&[END]);
        message
    }

    fn add(&mut self, data: &[u8]) {
        self.bytes[self.length..][..data.len()].copy_from_slice(data);
        self.length += data.len();
    }

    /// Some servers ignore messages that are shorter than this.
    pub fn as_slice(&self) -> &[u8] {
        &self.bytes
    }
}

/// Reads an answer, if it is for us.
pub fn parse(data: &[u8], number: u32, address: HardwareAddress) -> Option<Answer> {
    const FROM_SERVER: u8 = 2;

    if *data.first()? != FROM_SERVER
        || u32_at(data, 4)? != number
        || data.get(28..34)? != address
        || data.get(OPTIONS..OPTIONS + 4)? != MARK
    {
        return None;
    }
    let (mut kind, mut time) = (0, 3600);
    let (mut mask, mut router, mut server) = (None, None, None);
    let mut name_servers = [None; 2];
    let mut options = &data[OPTIONS + 4..];
    loop {
        let (&option, rest) = options.split_first()?;
        match option {
            0 => {
                options = rest;
                continue;
            }
            END => break,
            _ => {}
        }
        let (&length, rest) = rest.split_first()?;
        let value = rest.get(..usize::from(length))?;
        options = &rest[usize::from(length)..];
        match option {
            KIND => kind = *value.first()?,
            MASK => mask = address_at(value, 0),
            // There can be several, and the first one is the best.
            ROUTER => router = address_at(value, 0),
            NAME_SERVER => name_servers = [address_at(value, 0), address_at(value, 4)],
            SERVER => server = address_at(value, 0),
            LEASE_TIME => time = u32_at(value, 0)?,
            _ => {}
        }
    }
    if kind == REFUSED {
        return Some(Answer::Refused);
    }
    let own = address_at(data, 16)?;
    let mask = mask.unwrap_or(Ipv4Addr::new(255, 255, 255, 0));
    let is_usable = !own.is_unspecified()
        && !own.is_broadcast()
        && !own.is_multicast()
        && !own.is_loopback()
        && mask.to_bits().leading_ones() + mask.to_bits().trailing_zeros() == 32;
    let lease = Lease {
        address: own,
        mask,
        router,
        name_servers,
        server: server?,
        time: time.max(60),
    };
    match kind {
        OFFER if is_usable => Some(Answer::Offer(lease)),
        ACCEPTED if is_usable => Some(Answer::Accepted(lease)),
        _ => None,
    }
}

pub fn self_test() {
    let device = [2, 0, 0, 0, 0, 1];
    let mut answer = [0; 280];
    answer[0] = 2;
    answer[4..8].copy_from_slice(&7u32.to_be_bytes());
    answer[16..20].copy_from_slice(&[10, 0, 0, 5]);
    answer[28..34].copy_from_slice(&device);
    answer[236..240].copy_from_slice(&MARK);
    let options = [
        53, 1, 2, 1, 4, 255, 255, 255, 0, 0, 0, 3, 8, 10, 0, 0, 1, 10, 0, 0, 2, 51, 4, 0, 0, 14,
        16, 54, 4, 10, 0, 0, 1, 255,
    ];
    answer[240..][..options.len()].copy_from_slice(&options);
    let lease = Lease {
        address: Ipv4Addr::new(10, 0, 0, 5),
        mask: Ipv4Addr::new(255, 255, 255, 0),
        router: Some(Ipv4Addr::new(10, 0, 0, 1)),
        name_servers: [None; 2],
        server: Ipv4Addr::new(10, 0, 0, 1),
        time: 3600,
    };
    assert_eq!(parse(&answer, 7, device), Some(Answer::Offer(lease)));
    assert_eq!(parse(&answer, 8, device), None);
    assert_eq!(parse(&answer, 7, [2, 0, 0, 0, 0, 2]), None);
    for length in 0..240 + options.len() {
        assert_eq!(parse(&answer[..length], 7, device), None, "{length}");
    }
    answer[242] = 6;
    assert_eq!(parse(&answer, 7, device), Some(Answer::Refused));
    let request = Message::new(7, device, Some(&lease));
    assert!(request.length < 300);
    assert_eq!(request.as_slice()[OPTIONS + 4..][..3], [KIND, 1, REQUEST]);
}

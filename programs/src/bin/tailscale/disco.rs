//! How two devices find a direct way to each other: both send small messages to all
//! places where the other one could be, and use what gets an answer. These have their
//! own keys, because they are not part of the tunnel.

use crate::noise::{Key, Pair};
use alloc::vec::Vec;
use uno::network::{Ipv4Addr, Place};
use uno::tls::boxes::{BoxKey, NUMBER_SIZE};
use uno::tls::cipher::CODE_SIZE;

const MAGIC: &[u8; 6] = b"TS\xF0\x9F\x92\xAC";
const PING: u8 = 1;
const PONG: u8 = 2;
const CALL: u8 = 3;
const PLACE_SIZE: usize = 18;

/// Belongs to a ping and its answer.
pub type Number = [u8; 12];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// Asks for an answer. The key of the sender's tunnel tells who it is.
    Ping(Number, Key),
    /// Has the place where the ping came from.
    Pong(Number, Place),
    /// Asks to send pings to these places, so that routers let the answers through.
    Call(Vec<Place>),
}

/// Encrypts data for whoever has the other key, with a random number before it.
pub fn seal(key: &BoxKey, data: &mut [u8]) -> Vec<u8> {
    let mut number = [0; NUMBER_SIZE];
    uno::fill_with_random(&mut number);
    let code = key.seal(&number, data);
    [number.as_slice(), &code, data].concat()
}

pub fn open(key: &BoxKey, sealed: &[u8]) -> Option<Vec<u8>> {
    let (number, rest) = sealed.split_first_chunk::<NUMBER_SIZE>()?;
    let (code, data) = rest.split_at_checked(CODE_SIZE)?;
    let mut data = data.to_vec();
    key.open(number, &mut data, code).then_some(data)
}

/// The key of the sender, if this is one of these messages.
pub fn sender_of(packet: &[u8]) -> Option<Key> {
    packet.strip_prefix(MAGIC)?.first_chunk().copied()
}

/// Addresses are written as if they had 128 bits.
fn add_place(to: &mut Vec<u8>, (address, port): Place) {
    to.extend_from_slice(&address.to_ipv6_mapped().octets());
    to.extend_from_slice(&port.to_be_bytes());
}

fn read_place(data: &[u8]) -> Option<Place> {
    let (address, rest) = data.split_first_chunk::<16>()?;
    let address = core::net::Ipv6Addr::from(*address).to_ipv4_mapped()?;
    Some((address, u16::from_be_bytes(*rest.first_chunk()?)))
}

impl Message {
    pub fn seal(&self, own: &Pair, key: &BoxKey) -> Vec<u8> {
        let mut data = Vec::new();
        match self {
            Self::Ping(number, own_key) => {
                data.extend_from_slice(&[PING, 0]);
                data.extend_from_slice(number);
                data.extend_from_slice(own_key);
            }
            Self::Pong(number, place) => {
                data.extend_from_slice(&[PONG, 0]);
                data.extend_from_slice(number);
                add_place(&mut data, *place);
            }
            Self::Call(places) => {
                data.extend_from_slice(&[CALL, 0]);
                places.iter().for_each(|&place| add_place(&mut data, place));
            }
        }
        [MAGIC, own.public.as_slice(), &seal(key, &mut data)].concat()
    }

    /// Reads the part after the key of the sender.
    pub fn open(key: &BoxKey, packet: &[u8]) -> Option<Self> {
        let data = open(key, packet.get(MAGIC.len() + 32..)?)?;
        let (&[kind, _], data) = data.split_first_chunk::<2>()?;
        match kind {
            PING => {
                let (number, rest) = data.split_first_chunk()?;
                Some(Self::Ping(*number, *rest.first_chunk()?))
            }
            PONG => {
                let (number, rest) = data.split_first_chunk()?;
                Some(Self::Pong(*number, read_place(rest)?))
            }
            CALL => {
                let (places, _) = data.as_chunks::<PLACE_SIZE>();
                let places = places.iter().filter_map(|place| read_place(place));
                Some(Self::Call(places.collect()))
            }
            _ => None,
        }
    }
}

/// Could another device be at this place? Those inside of the tunnel cannot.
pub fn is_usable((address, port): Place) -> bool {
    let [first, second, ..] = address.octets();
    let is_inside = first == 100 && (64..128).contains(&second);
    port != 0
        && !(is_inside
            || address.is_loopback()
            || address.is_unspecified()
            || address.is_multicast()
            || address.is_broadcast())
}

/// STUN: asks a server from which place our packets come, after all routers.
pub mod stun {
    use super::{Ipv4Addr, Number, Place, Vec};

    const COOKIE: [u8; 4] = [0x21, 0x12, 0xA4, 0x42];
    const PLACE: u16 = 0x0001;
    const HIDDEN_PLACE: u16 = 0x0020;
    /// The servers of Tailscale only answer programs that say this.
    const SOFTWARE: &[u8] = b"\x80\x22\x00\x08tailnode";
    const CHECK: [u8; 4] = [0x80, 0x28, 0, 4];

    pub fn question(number: &Number) -> Vec<u8> {
        let length = (SOFTWARE.len() + 8) as u8;
        let mut question = [&[0, 1, 0, length], &COOKIE, number.as_slice(), SOFTWARE].concat();
        let check = checksum(&question) ^ 0x5354_554E;
        question.extend_from_slice(&CHECK);
        question.extend_from_slice(&check.to_be_bytes());
        question
    }

    fn checksum(data: &[u8]) -> u32 {
        let mut rest = u32::MAX;
        for byte in data {
            rest ^= u32::from(*byte);
            for _ in 0..8 {
                rest = rest >> 1 ^ if rest & 1 != 0 { 0xEDB8_8320 } else { 0 };
            }
        }
        !rest
    }

    /// Our place, and to which question this is the answer.
    pub fn read_answer(data: &[u8]) -> Option<(Number, Place)> {
        let data = data.strip_prefix(&[1, 1])?;
        let (length, data) = data.split_first_chunk()?;
        let data = data.strip_prefix(&COOKIE)?;
        let (number, data) = data.split_first_chunk()?;
        let mut data = data.get(..u16::from_be_bytes(*length).into())?;
        while let Some((&[a, b, c, d], rest)) = data.split_first_chunk() {
            let length = usize::from(u16::from_be_bytes([c, d]));
            let content = rest.get(..length)?;
            let kind = u16::from_be_bytes([a, b]);
            if let (PLACE | HIDDEN_PLACE, &[_, 1, e, f, g, h, i, j]) = (kind, content) {
                let hide = if kind == HIDDEN_PLACE { COOKIE } else { [0; 4] };
                let port = u16::from_be_bytes([e ^ hide[0], f ^ hide[1]]);
                let address = [g ^ hide[0], h ^ hide[1], i ^ hide[2], j ^ hide[3]];
                return Some((*number, (Ipv4Addr::from(address), port)));
            }
            data = rest.get(length.next_multiple_of(4)..)?;
        }
        None
    }

    pub fn self_test() {
        assert_eq!(checksum(b"123456789"), 0xCBF4_3926);
        let number = [7; 12];
        let mut answer = [&[1, 1, 0, 12], &COOKIE, number.as_slice()].concat();
        answer.extend_from_slice(&[0, 0x20, 0, 8, 0, 1, 0x21 ^ 0x12, 0x12 ^ 0x34]);
        answer.extend_from_slice(&[0x21 ^ 1, 0x12 ^ 2, 0xA4 ^ 3, 0x42 ^ 4]);
        let place = (Ipv4Addr::new(1, 2, 3, 4), 0x1234);
        assert_eq!(read_answer(&answer), Some((number, place)));
        for length in 0..answer.len() {
            assert_eq!(read_answer(&answer[..length]), None);
        }
    }
}

pub fn self_test() {
    stun::self_test();
    let (one, two) = (Pair::new(), Pair::new());
    let there = BoxKey::new(&one.secret, &two.public);
    let back = BoxKey::new(&two.secret, &one.public);
    let place = (Ipv4Addr::new(192, 168, 1, 7), 41641);
    for message in [
        Message::Ping([1; 12], [2; 32]),
        Message::Pong([3; 12], place),
        Message::Call([place, place].to_vec()),
    ] {
        let mut packet = message.seal(&one, &there);
        assert_eq!(sender_of(&packet), Some(one.public));
        assert_eq!(Message::open(&back, &packet), Some(message));
        packet[60] ^= 1;
        assert_eq!(Message::open(&back, &packet), None);
    }
    assert!(is_usable(place) && !is_usable((Ipv4Addr::new(100, 100, 1, 2), 1)));
}

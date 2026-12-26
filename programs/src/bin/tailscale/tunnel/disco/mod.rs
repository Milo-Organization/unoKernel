//! How two devices find a direct way to each other: both send small messages to all
//! places where the other one could be, and use what gets an answer. These have their
//! own keys, because they are not part of the tunnel.

pub mod stun;

use crate::tunnel::noise::{Key, Pair};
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

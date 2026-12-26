//! STUN: asks a server from which place our packets come, after all routers.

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

//! Answers questions for the addresses of other devices in the network, by name.

use alloc::vec::Vec;
use uno::network::Ipv4Addr;

/// Tailscale has given this address to the name server that is on every device.
pub const SERVER: Ipv4Addr = Ipv4Addr::new(100, 100, 100, 100);
const PORT: u16 = 53;
const HEADER: usize = 12;
const ADDRESS: [u8; 2] = [0, 1];
const INTERNET: [u8; 2] = [0, 1];

/// Reads a packet to the name server, and makes the one with the answer. `find` gets a
/// name with dots.
pub fn answer(packet: &[u8], find: impl FnOnce(&str) -> Option<Ipv4Addr>) -> Option<Vec<u8>> {
    let start = usize::from(packet.first()? & 0xF) * 4;
    let ports = *packet.get(start..)?.first_chunk::<4>()?;
    let question = packet.get(start + 8..)?;
    if ports[2..] != PORT.to_be_bytes() || packet[9] != 17 || question.len() < HEADER {
        return None;
    }
    // One question, and no answer yet.
    if question[2] & 0x80 != 0 || question[4..6] != [0, 1] {
        return None;
    }
    let (mut name, mut place) = (Vec::new(), HEADER);
    loop {
        let length = usize::from(*question.get(place)?);
        place += 1;
        if length == 0 {
            break;
        }
        if length > 63 || name.len() > 255 {
            return None;
        }
        if !name.is_empty() {
            name.push(b'.');
        }
        name.extend_from_slice(question.get(place..place + length)?);
        place += length;
    }
    let kind = question.get(place..place + 4)?;
    let address = find(str::from_utf8(&name).ok()?);
    let mut content = question[..place + 4].to_vec();
    // An answer from someone who knows, or that there is no such name.
    let code = if address.is_none() { 3 } else { 0 };
    content[2..HEADER].copy_from_slice(&[0x85, 0x80 | code, 0, 1, 0, 0, 0, 0, 0, 0]);
    if let Some(address) = address.filter(|_| kind[..2] == ADDRESS && kind[2..] == INTERNET) {
        content[7] = 1;
        // The name from the question, for ten minutes at most.
        content.extend_from_slice(&[0xC0, HEADER as u8, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4]);
        content.extend_from_slice(&address.octets());
    }

    let mut answer = Vec::with_capacity(28 + content.len());
    let length = 28 + content.len() as u16;
    answer.extend_from_slice(&[0x45, 0]);
    answer.extend_from_slice(&length.to_be_bytes());
    answer.extend_from_slice(&[0, 0, 0x40, 0, 64, 17, 0, 0]);
    answer.extend_from_slice(&packet[16..20]);
    answer.extend_from_slice(&packet[12..16]);
    let sum = answer.as_chunks::<2>().0.iter().fold(0u32, |sum, &pair| {
        let sum = sum + u32::from(u16::from_be_bytes(pair));
        (sum & 0xFFFF) + (sum >> 16)
    });
    answer[10..12].copy_from_slice(&(!(sum as u16)).to_be_bytes());
    answer.extend_from_slice(&[ports[2], ports[3], ports[0], ports[1]]);
    answer.extend_from_slice(&(length - 20).to_be_bytes());
    // Nobody can have changed it on the way, so it goes without a checksum.
    answer.extend_from_slice(&[0, 0]);
    answer.extend_from_slice(&content);
    Some(answer)
}

pub fn self_test() {
    let mut packet = Vec::from([0x45, 0, 0, 0, 0, 0, 0, 0, 64, 17, 0, 0]);
    packet.extend_from_slice(&[100, 64, 0, 1, 100, 100, 100, 100]);
    packet.extend_from_slice(&[0xC0, 1, 0, 53, 0, 0, 0, 0]);
    packet.extend_from_slice(&[9, 9, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    packet.extend_from_slice(b"\x02pc\x04home\x00\x00\x01\x00\x01");
    let address = Ipv4Addr::new(100, 64, 0, 9);
    let find = |name: &str| (name == "pc.home").then_some(address);
    let there = answer(&packet, find).expect("it is a question");
    assert_eq!(there[16..20], [100, 64, 0, 1]);
    assert_eq!(there[28..32], [9, 9, 0x85, 0x80]);
    assert_eq!(there[there.len() - 4..], address.octets());
    let missing = answer(&packet, |_| None).expect("it is a question");
    assert_eq!(missing[31], 0x83);
    for length in 0..packet.len() {
        let _ = answer(&packet[..length], find);
    }
}

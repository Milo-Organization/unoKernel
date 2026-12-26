//! Two connections that talk to each other, over a bad line.

use super::{Connection, TRIES, parse};
use crate::abi::Error;
use crate::network::packet::Packet;
use core::net::Ipv4Addr;

/// Connects two ends without a network between them, but with one that loses
/// packets and mixes them up.
pub fn self_test() {
    use crate::util::sync::SpinLock;

    const SIZE: u32 = 300_000;
    const QUEUE: usize = 64;
    /// These are too big for a stack.
    static QUEUES: SpinLock<[[Packet; QUEUE]; 2]> =
        SpinLock::new([const { [const { Packet::EMPTY }; QUEUE] }; 2]);

    let mut queues = QUEUES.lock();
    let addresses = [Ipv4Addr::new(10, 0, 0, 1), Ipv4Addr::new(10, 0, 0, 2)];
    let (own, other) = ((addresses[0], 1000), (addresses[1], 80));
    // How many of 100 packets get lost, and how many go to the wrong place.
    for (lost, mixed) in [(0, 0), (0, 30), (10, 0), (10, 20)] {
        let mut lengths = [0; 2];
        let mut random = 12345u32;
        let mut chance = |percent: u32| {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12345);
            random >> 16 & 0x7FFF < percent * 0x8000 / 100
        };
        // Close to the point where numbers start over.
        let asking = Connection::ask(own, other, u32::MAX - 1000).expect("there is memory");
        let mut ends = [Some(asking), None];
        let (mut sent, mut received) = (0u32, 0u32);
        let byte = |number: u32| (number % 253) as u8;
        let mut now = 0;
        loop {
            now += 5;
            assert!(now < 3_000_000, "{lost} and {mixed} take forever");
            for side in 0..2 {
                // Take everything from the queue, in some order.
                let count = core::mem::take(&mut lengths[side]);
                for i in 0..count {
                    if chance(mixed) && i + 1 < count {
                        queues[side].swap(i, i + 1);
                    }
                    if chance(lost) {
                        continue;
                    }
                    let packet = &queues[side][i];
                    let ip = crate::network::packet::parse_ip(&packet.as_slice()[14..]);
                    let ip = ip.expect("it is not damaged");
                    let segment = parse(&ip).expect("it is not damaged");
                    if ends[side].is_none() {
                        assert!(segment.is_start());
                        let new = Connection::agree(other, own, 77, &segment);
                        ends[side] = Some(new.expect("there is memory"));
                    } else if let Some(end) = &mut ends[side] {
                        end.handle(&segment, now);
                    }
                }
                let Some(end) = &mut ends[side] else {
                    continue;
                };
                assert_eq!(end.problem(), None, "{lost} and {mixed}");
                if side == 0 && end.is_open() {
                    let mut data = [0; 700];
                    for (byte_at, number) in data.iter_mut().zip(sent..SIZE) {
                        *byte_at = byte(number);
                    }
                    let left = data.len().min((SIZE - sent) as usize);
                    if left > 0 {
                        sent += end.send(&data[..left]).expect("it is open") as u32;
                    } else {
                        end.close(now);
                    }
                } else if side == 1 && (end.received.len() > 40_000 || now % 200 == 0) {
                    // It is slow, so that the other one runs out of room.
                    let mut data = [0; 900];
                    while let Ok(Some(count)) = end.receive(&mut data) {
                        for &value in &data[..count] {
                            assert_eq!(value, byte(received), "at {received}");
                            received += 1;
                        }
                        if count == 0 {
                            end.close(now);
                            break;
                        }
                    }
                }
                let from = ([2; 6], addresses[side]);
                let (queue, length) = (&mut queues[1 - side], &mut lengths[1 - side]);
                end.go_on(now, |segment| {
                    if *length < QUEUE {
                        queue[*length] = segment.to_packet(from, addresses[1 - side]);
                        *length += 1;
                    }
                });
            }
            let is_over = |end: &Option<Connection>| {
                end.as_ref()
                    .is_some_and(|end| end.is_closed && end.is_end_confirmed)
            };
            if ends.iter().all(is_over) {
                break;
            }
        }
        assert_eq!((sent, received), (SIZE, SIZE));
    }

    // Nobody answers.
    let mut lonely = Connection::ask(own, other, 5).expect("there is memory");
    let mut count = 0;
    for now in (0..400_000).step_by(100) {
        lonely.go_on(now, |_| count += 1);
    }
    assert_eq!(
        (lonely.problem(), count),
        (Some(Error::TimedOut), TRIES + 1)
    );
    // Someone says no.
    let mut refused = Connection::ask(own, other, 5).expect("there is memory");
    let mut refusal = None;
    refused.go_on(0, |segment| refusal = segment.refusal());
    let mut refusal = refusal.expect("the question can be refused");
    refusal.confirmed += 1;
    refused.handle(&refusal, 1);
    assert_eq!(refused.problem(), None, "that was not for this question");
    refusal.confirmed -= 1;
    refused.handle(&refusal, 1);
    assert_eq!(refused.problem(), Some(Error::Refused));
}

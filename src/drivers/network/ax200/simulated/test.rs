//! Checks the driver with the card that is not real.

use super::{ADDRESS, Air, Fault, LIST_SIZE, new_card};
use crate::drivers::network::ax200::firmware::{self, Firmware};
use crate::drivers::network::ax200::messages;
use crate::drivers::network::{RADIO_CAPACITY, Radio, Target};

/// Sends back what it gets.
pub(super) struct Echo(pub(super) Option<([u8; RADIO_CAPACITY], usize, u8)>);

impl Air for Echo {
    fn handle(&mut self, packet: &[u8], channel: u8) {
        let mut copy = [0; RADIO_CAPACITY];
        copy[..packet.len()].copy_from_slice(packet);
        self.0 = Some((copy, packet.len(), channel));
    }

    fn take(&mut self, buffer: &mut [u8; RADIO_CAPACITY]) -> Option<(usize, u8)> {
        let (packet, length, channel) = self.0.take()?;
        *buffer = packet;
        Some((length, channel))
    }
}

/// The rest of the tests are in `crate::network::wifi`. This is about what goes
/// wrong.
pub fn self_test(real_file: Option<&[u8]>) {
    firmware::self_test();
    if let Some(file) = real_file {
        let firmware = Firmware::parse(file).expect("it is fine");
        let mut counts = [0; 3];
        firmware.sections().for_each(|(part, _)| counts[part] += 1);
        assert_eq!((counts, firmware.radio), ([14, 15, 19], 0x0033_0018));
        crate::println!("wi-fi: the real firmware file is fine, {}", firmware.name());
    }

    let mut buffer = [0; RADIO_CAPACITY];
    let mut card = new_card(Echo(None));
    assert_eq!((card.address(), card.problem()), (ADDRESS, None));
    // More messages than there is room for.
    for _ in 0..LIST_SIZE + 10 {
        card.search();
        assert!(card.is_searching());
        assert_eq!(card.receive(&mut buffer), None);
        assert_eq!(card.receive(&mut buffer), None);
        assert!(!card.is_searching());
    }
    let target = Target {
        address: [2, 0, 0, 0, 0, 1],
        channel: 40,
        interval: 100,
    };
    // Nothing gets sent without somewhere to send it.
    assert!(!card.send(&[8; 30]));
    card.search();
    assert!(card.prepare(target) && !card.is_searching());
    // All lengths and kinds, and more packets than there is room for.
    for length in (34..=RADIO_CAPACITY).step_by(3) {
        for (kind, flags) in [(0x08, 0), (0x88, 0), (0x08, 0x40), (0x88, 0x40), (0xB0, 0)] {
            let mut packet: [u8; RADIO_CAPACITY] = core::array::from_fn(|place| place as u8);
            packet[..2].copy_from_slice(&[kind, flags]);
            assert!(card.send(&packet[..length]));
            assert_eq!(card.receive(&mut buffer), Some(length));
            assert_eq!(buffer[..length], packet[..length]);
            assert_eq!(card.signal(), -52);
        }
    }
    assert!(!card.send(&buffer[..23]));
    assert!(card.prepare(target));
    card.leave();
    assert!(card.link.bus().is_idle());

    for (fault, problem) in [
        (Fault::Gone, "the card is gone"),
        (Fault::Crash, "its firmware crashed"),
        (
            Fault::TurnedOff,
            "a switch or key of this device turned Wi-Fi off",
        ),
        (Fault::Ignore(messages::SEARCH), "it does not answer"),
        (
            Fault::Refuse(messages::SEARCH),
            "it refuses to do something",
        ),
    ] {
        card.link.bus().fault = fault;
        card.search();
        card.receive(&mut buffer);
        assert_eq!(card.problem(), Some(problem));
        assert!(!card.is_searching() && !card.prepare(target));
        assert!(!card.send(&[8; 30]) && card.receive(&mut buffer).is_none());
        card.link.bus().fault = Fault::None;
        // It has to start again to work again.
        card.search();
        assert_eq!(card.problem(), Some(problem));
        assert_eq!(card.start(), Ok(()));
        card.search();
        assert!(card.is_searching());
        card.receive(&mut buffer);
        card.receive(&mut buffer);
        assert!(!card.is_searching());
    }
    for fault in [Fault::Gone, Fault::TurnedOff, Fault::NoStart] {
        card.link.bus().fault = fault;
        assert!(card.start().is_err() && card.problem().is_some());
    }
    card.link.bus().fault = Fault::None;
    assert_eq!(card.start(), Ok(()));
}

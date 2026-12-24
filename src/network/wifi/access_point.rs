//! A simulated access point, to test everything that a radio is not needed for.
//! It sends back every packet that it gets.

use super::frame::{self, EVERYONE, Frame};
use super::keys::{self, KEY_MESSAGE, TestNetwork};
use super::{Problem, Radio, Security, Station, Step};
use crate::drivers::network::{FRAME_CAPACITY, HardwareAddress};
use crate::util::sha1;

const OWN: HardwareAddress = [2, 0, 0, 0, 0, 1];
const STATION: HardwareAddress = [2, 0, 0, 0, 0, 2];
const NAME: &[u8] = b"miloNet";
const PASSWORD: &str = "correct horse";
const CHANNEL: u8 = 6;
const MAX_FRAMES: usize = 8;

struct AccessPoint {
    /// Without a password, everyone can join.
    network: Option<TestNetwork>,
    /// It is far away sometimes.
    is_in_reach: bool,
    /// Ignores this many answers to the third message, as if they got lost.
    lost_answers: u32,
    has_sent_third: bool,
    channel: u8,
    number: u16,
    frames: [Option<Frame>; MAX_FRAMES],
    /// The last packet with content, which someone could have recorded.
    last_data: Option<([u8; frame::CAPACITY], usize)>,
}

impl AccessPoint {
    fn new(password: Option<&str>) -> Self {
        let network = password.map(|password| {
            let key = sha1::key_from_password(password.as_bytes(), NAME);
            TestNetwork::new(key, [OWN, STATION])
        });
        Self {
            network,
            is_in_reach: true,
            lost_answers: 0,
            has_sent_third: false,
            channel: 0,
            number: 0,
            frames: [const { None }; MAX_FRAMES],
            last_data: None,
        }
    }

    fn push(&mut self, frame: Frame) {
        let place = self.frames.iter_mut().find(|place| place.is_none());
        *place.expect("there is room") = Some(frame);
    }

    fn frame(&mut self, kind: u8, flags: u8, to: HardwareAddress) -> Frame {
        self.number += 1;
        Frame::new(kind, flags, [to, OWN, OWN], self.number)
    }

    fn send_beacon(&mut self) {
        let mut beacon = self.frame(frame::BEACON, 0, EVERYONE);
        let has_password = self.network.is_some();
        beacon.add(&[0; 8]);
        beacon.add(&[100, 0, 1 | (has_password as u8) << 4, 0]);
        beacon.add_element(frame::NAME, NAME);
        beacon.add_element(frame::CHANNEL, &[CHANNEL]);
        if has_password {
            beacon.add_element(frame::SECURITY, &keys::SECURITY);
        }
        self.push(beacon);
    }

    fn send_key_message(&mut self, message: keys::Message) {
        let content = [
            &frame::CONTENT_START[..],
            &KEY_MESSAGE.to_be_bytes(),
            message.as_slice(),
        ];
        let network = self.network.as_ref().expect("there is a password");
        let is_ready = network.keys.are_ready();
        let flags = frame::FROM_NETWORK | if is_ready { frame::IS_ENCRYPTED } else { 0 };
        let mut frame = self.frame(frame::DATA, flags, STATION);
        if is_ready {
            let network = self.network.as_mut().expect("there is a password");
            frame = network.keys.seal(frame, &content).expect("it has keys");
        } else {
            content.iter().for_each(|part| frame.add(part));
        }
        self.push(frame);
    }

    fn handle(&mut self, packet: &[u8]) {
        let received = frame::parse(packet).expect("it is not damaged");
        assert_eq!((received.to, received.from), (OWN, STATION));
        match received.kind {
            frame::PROVE => {
                let mut answer = self.frame(frame::PROVE, 0, STATION);
                answer.add(&[0, 0, 2, 0, 0, 0]);
                self.push(answer);
            }
            frame::JOIN => {
                let elements = &received.content[4..];
                assert_eq!(frame::element(elements, frame::NAME), Some(NAME));
                let security = frame::element(elements, frame::SECURITY);
                assert_eq!(security.is_some(), self.network.is_some());
                let mut answer = self.frame(frame::JOIN_ANSWER, 0, STATION);
                answer.add(&[1, 0, 0, 0, 1, 0xC0]);
                self.push(answer);
                self.has_sent_third = false;
                if let Some(network) = &mut self.network {
                    network.keys = Default::default();
                    let first = network.first();
                    self.send_key_message(first);
                }
            }
            frame::DATA => self.handle_data(&received),
            frame::REJECT => {}
            kind => panic!("nobody asked for {kind:#x}"),
        }
    }

    fn handle_data(&mut self, received: &frame::Received) {
        assert_eq!(received.flags & 3, frame::TO_NETWORK);
        let mut buffer = [0; frame::CAPACITY];
        let content = if received.is_encrypted() {
            let network = self.network.as_mut().expect("there is a password");
            let length = network.keys.open(received, &mut buffer);
            &buffer[..length.expect("it has the same key")]
        } else {
            received.content
        };
        let content = content
            .strip_prefix(&frame::CONTENT_START)
            .expect("all of them have this");
        if let Some(message) = content.strip_prefix(&KEY_MESSAGE.to_be_bytes()) {
            self.handle_key_message(message);
            return;
        }
        assert_eq!(received.is_encrypted(), self.network.is_some());
        self.send_back(received.third, content);
    }

    fn handle_key_message(&mut self, message: &[u8]) {
        let network = self.network.as_mut().expect("there is a password");
        if self.has_sent_third {
            assert!(network.check_answer(message));
            if self.lost_answers > 0 {
                self.lost_answers -= 1;
                network.keys = Default::default();
                let third = network.third();
                self.send_key_message(third);
            }
        } else if network.check_second(message) {
            let third = network.third();
            self.send_key_message(third);
            self.has_sent_third = true;
        } else {
            let mut answer = self.frame(frame::REJECT, 0, STATION);
            answer.add(&[15, 0]);
            self.push(answer);
        }
    }

    /// Packets for everyone go to everyone, and all others back to the sender.
    fn send_back(&mut self, to: HardwareAddress, content: &[u8]) {
        let is_for_all = to == EVERYONE;
        let flag = if self.network.is_some() {
            frame::IS_ENCRYPTED
        } else {
            0
        };
        self.number += 1;
        let receiver = if is_for_all { EVERYONE } else { STATION };
        let other = [2, 0, 0, 0, 0, 3];
        let addresses = [receiver, OWN, other];
        let mut frame = Frame::new(
            frame::DATA,
            frame::FROM_NETWORK | flag,
            addresses,
            self.number,
        );
        let parts = [&frame::CONTENT_START[..], content];
        match &mut self.network {
            Some(network) if is_for_all => frame = network.seal_for_all(frame, &parts),
            Some(network) => frame = network.keys.seal(frame, &parts).expect("it has keys"),
            None => parts.iter().for_each(|part| frame.add(part)),
        }
        let data = frame.as_slice();
        let mut copy = [0; frame::CAPACITY];
        copy[..data.len()].copy_from_slice(data);
        self.last_data = Some((copy, data.len()));
        self.push(frame);
    }
}

impl Radio for AccessPoint {
    fn address(&self) -> HardwareAddress {
        STATION
    }

    fn channels(&self) -> &[u8] {
        &[1, CHANNEL, 11]
    }

    fn set_channel(&mut self, channel: u8) {
        self.channel = channel;
    }

    fn send(&mut self, packet: &[u8]) -> bool {
        if self.is_in_reach && self.channel == CHANNEL {
            self.handle(packet);
        }
        true
    }

    fn receive(&mut self, buffer: &mut [u8; frame::CAPACITY]) -> Option<usize> {
        let frame = self.frames[0].take()?;
        self.frames.rotate_left(1);
        if !self.is_in_reach || self.channel != CHANNEL {
            return Some(0);
        }
        let data = frame.as_slice();
        buffer[..data.len()].copy_from_slice(data);
        Some(data.len())
    }
}

/// Lets time pass until something is true, and returns whether that happened.
fn run(
    station: &mut Station<AccessPoint>,
    now: &mut u64,
    is_done: impl Fn(&Station<AccessPoint>) -> bool,
) -> bool {
    let mut buffer = [0; FRAME_CAPACITY];
    for _ in 0..1000 {
        *now += 10;
        if now.is_multiple_of(100) {
            station.radio.send_beacon();
        }
        station.update(*now);
        while station.receive(&mut buffer, *now).is_some() {}
        if is_done(station) {
            return true;
        }
    }
    false
}

/// Sends a packet, and checks that it comes back.
fn check_echo(station: &mut Station<AccessPoint>, to: HardwareAddress, now: u64) {
    let mut packet = [0; 200];
    packet[..6].copy_from_slice(&to);
    packet[6..12].copy_from_slice(&STATION);
    packet[12..14].copy_from_slice(&[8, 0]);
    for (i, byte) in packet[14..].iter_mut().enumerate() {
        *byte = i as u8;
    }
    assert!(station.send(&packet));
    let mut buffer = [0; FRAME_CAPACITY];
    assert_eq!(station.receive(&mut buffer, now), Some(packet.len()));
    assert_eq!(buffer[12..packet.len()], packet[12..]);
    assert_eq!(buffer[..6], if to == EVERYONE { EVERYONE } else { STATION });
}

pub fn self_test() {
    const OTHER: HardwareAddress = [2, 0, 0, 0, 0, 3];
    let start = |password| Station::new(AccessPoint::new(password), [1; 32]);
    let mut now = 0;
    let mut buffer = [0; FRAME_CAPACITY];

    // Without a password.
    let mut open = start(None);
    assert!(open.join(NAME, ""));
    assert!(run(&mut open, &mut now, Station::is_connected));
    check_echo(&mut open, OTHER, now);
    check_echo(&mut open, EVERYONE, now);
    // Someone uses the name of a network that should have a password.
    assert!(open.join(NAME, PASSWORD));
    let is_unsupported = |s: &Station<_>| s.problem == Some(Problem::Unsupported);
    assert!(run(&mut open, &mut now, is_unsupported));

    // With one.
    let mut station = start(Some(PASSWORD));
    station.radio.lost_answers = 2;
    assert!(!station.join(NAME, "short"));
    assert!(station.join(NAME, PASSWORD));
    assert!(run(&mut station, &mut now, Station::is_connected));
    let network = station.networks[0].expect("it was found");
    assert_eq!(network.name.to_text().as_str(), "miloNet");
    assert_eq!(
        (network.channel, network.security),
        (CHANNEL, Security::Password)
    );
    // The answers that got lost come again.
    assert_eq!(station.receive(&mut buffer, now), None);
    for _ in 0..20 {
        check_echo(&mut station, OTHER, now);
        check_echo(&mut station, EVERYONE, now);
    }

    // Someone sends an old packet again, one without encryption, or a changed one.
    let (data, length) = station.radio.last_data.expect("there was one");
    let fakes: [fn(&mut [u8]); 3] = [
        |_| {},
        |data| data[1] &= !frame::IS_ENCRYPTED,
        |data| data[24] += 1,
    ];
    for change in fakes {
        let mut fake = Frame::new(0, 0, [[0; 6]; 3], 0);
        fake.add(&data[frame::HEADER..length]);
        fake.as_mut_slice()[..frame::HEADER].copy_from_slice(&data[..frame::HEADER]);
        change(fake.as_mut_slice());
        station.radio.push(fake);
        assert_eq!(station.receive(&mut buffer, now), None);
    }

    // The network changes the key for packets to everyone.
    let network = station.radio.network.as_mut().expect("there is a password");
    let message = network.renew();
    station.radio.send_key_message(message);
    assert_eq!(station.receive(&mut buffer, now), None);
    check_echo(&mut station, EVERYONE, now);
    check_echo(&mut station, OTHER, now);

    // It goes out of reach, and comes back.
    station.radio.is_in_reach = false;
    assert!(run(&mut station, &mut now, |s| !s.is_connected()));
    assert!(!station.send(&[0; 60]));
    station.radio.is_in_reach = true;
    assert!(run(&mut station, &mut now, Station::is_connected));
    check_echo(&mut station, OTHER, now);
    station.leave();
    assert!(!station.is_connected() && station.current.is_none());

    assert!(station.join(NAME, "wrong password"));
    let is_wrong = |s: &Station<_>| s.problem == Some(Problem::WrongPassword);
    assert!(run(&mut station, &mut now, is_wrong));
    assert!(station.join(b"nowhere", ""));
    let is_missing = |s: &Station<_>| s.problem == Some(Problem::NotFound);
    assert!(run(&mut station, &mut now, is_missing));
    assert!(matches!(station.step, Step::Searching(_)));
}

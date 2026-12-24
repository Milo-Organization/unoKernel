//! WPA2: how a device and a network prove to each other that they know the
//! password, agree on keys, and encrypt what they send with those.

use super::frame::{self, Received};
use crate::drivers::network::HardwareAddress;
use crate::util::aes::{Cipher, Key, is_same};
use crate::util::sha1::Signer;

/// What we ask for: the encryption CCMP for everything, and a password.
pub const SECURITY: [u8; 20] = [
    1, 0, // version
    0, 0x0F, 0xAC, 4, // for packets to everyone
    1, 0, 0, 0x0F, 0xAC, 4, // for all other packets
    1, 0, 0, 0x0F, 0xAC, 2, // how to prove who we are
    0, 0, // nothing special
];

/// The kind of messages about keys, where Ethernet has the kind of the content.
pub const KEY_MESSAGE: u16 = 0x888E;

/// Can we join a network with this security element?
pub fn is_supported(security: &[u8]) -> bool {
    const ENCRYPTION: [u8; 4] = [0, 0x0F, 0xAC, 4];
    const PASSWORD: [u8; 4] = [0, 0x0F, 0xAC, 2];
    /// The network insists on something that we do not have.
    const NEEDS_PROTECTED_MANAGEMENT: u8 = 1 << 6;

    let check = || {
        let list = |start: usize| {
            let count = usize::from(*security.get(start)?);
            security.get(start + 2..start + 2 + count * 4)
        };
        let ciphers = list(6)?;
        let ways = list(8 + ciphers.len())?;
        let flags = security.get(10 + ciphers.len() + ways.len());
        Some(
            security.get(..2)? == [1, 0]
                && security.get(2..6)? == ENCRYPTION
                && ciphers.as_chunks().0.contains(&ENCRYPTION)
                && ways.as_chunks().0.contains(&PASSWORD)
                && flags.is_none_or(|flags| flags & NEEDS_PROTECTED_MANAGEMENT == 0),
        )
    };
    check().unwrap_or(false)
}

/// A key, and which packets it was used for already.
struct Direction {
    cipher: Cipher,
    /// The number of the last packet. Older ones are copies that someone made.
    last: u64,
}

const COUNTER: usize = 8;
const CODE: usize = 8;

impl Direction {
    fn new(key: &Key, last: u64) -> Self {
        Self {
            cipher: Cipher::new(key),
            last,
        }
    }
}

/// The parts of the header that must not change on the way.
fn protected_header(frame: &Received) -> ([u8; 24], usize) {
    let mut data = [0; 24];
    let header = frame.header;
    data[0] = header[0] & 0x8F;
    data[1] = header[1] & 0xC7;
    data[2..20].copy_from_slice(&header[4..22]);
    data[20] = header[22] & 0xF;
    let has_priority = header.len() > frame::HEADER;
    data[22] = frame.priority;
    (data, if has_priority { 24 } else { 22 })
}

/// A number that is different for every packet.
fn packet_number(frame: &Received, count: u64) -> [u8; 13] {
    let mut number = [0; 13];
    number[0] = frame.priority;
    number[1..7].copy_from_slice(&frame.from);
    number[7..].copy_from_slice(&count.to_be_bytes()[2..]);
    number
}

/// Encrypts the content of a packet. It needs `COUNTER` free bytes before the
/// content, and `CODE` after it.
fn seal(direction: &mut Direction, key_number: u8, data: &mut [u8], header: usize) -> Option<()> {
    const HAS_LONG_COUNTER: u8 = 1 << 5;

    direction.last += 1;
    let [_, _, f, e, d, c, b, a] = direction.last.to_be_bytes();
    let counter = [a, b, 0, HAS_LONG_COUNTER | key_number << 6, c, d, e, f];
    data[header..header + COUNTER].copy_from_slice(&counter);
    let received = frame::parse(data)?;
    let (protected, length) = protected_header(&received);
    let number = packet_number(&received, direction.last);
    let end = data.len() - CODE;
    let content = &mut data[header + COUNTER..end];
    let cipher = &direction.cipher;
    let code = cipher.seal(&number, &protected[..length], content);
    data[end..].copy_from_slice(&code);
    Some(())
}

/// Decrypts a packet, and puts its content in the buffer. Returns its length.
fn open(direction: &mut Direction, frame: &Received, buffer: &mut [u8]) -> Option<usize> {
    let &[a, b, _, _, c, d, e, f] = frame.content.first_chunk::<COUNTER>()?;
    let count = u64::from_be_bytes([0, 0, f, e, d, c, b, a]);
    if count <= direction.last {
        return None;
    }
    let end = frame.content.len().checked_sub(CODE)?;
    let content = frame.content.get(COUNTER..end)?;
    let buffer = buffer.get_mut(..content.len())?;
    buffer.copy_from_slice(content);
    let (protected, length) = protected_header(frame);
    let number = packet_number(frame, count);
    let code = &frame.content[end..];
    let cipher = &direction.cipher;
    cipher
        .open(&number, &protected[..length], buffer, code)
        .then(|| direction.last = count)?;
    Some(buffer.len())
}

/// The keys of a connection.
#[derive(Default)]
pub struct Keys {
    sending: Option<Direction>,
    receiving: Option<Direction>,
    /// For packets to everyone. The network changes these from time to time.
    shared: [Option<(Key, Direction)>; 4],
}

impl Keys {
    pub fn are_ready(&self) -> bool {
        self.sending.is_some()
    }

    fn set_own(&mut self, key: &Key) {
        self.sending = Some(Direction::new(key, 0));
        self.receiving = Some(Direction::new(key, 0));
    }

    /// Setting the same key again must not make old packets work again.
    fn set_shared(&mut self, number: u8, key: &Key, last: u64) {
        let place = &mut self.shared[usize::from(number & 3)];
        if !matches!(place, Some((old, _)) if old == key) {
            *place = Some((*key, Direction::new(key, last)));
        }
    }

    /// Makes the packet with this header and content.
    pub fn seal(&mut self, header: frame::Frame, content: &[&[u8]]) -> Option<frame::Frame> {
        let mut frame = header;
        let length = frame.as_slice().len();
        frame.add(&[0; COUNTER]);
        for part in content {
            frame.add(part);
        }
        frame.add(&[0; CODE]);
        seal(self.sending.as_mut()?, 0, frame.as_mut_slice(), length)?;
        Some(frame)
    }

    pub fn open(&mut self, frame: &Received, buffer: &mut [u8]) -> Option<usize> {
        let direction = if frame.to[0] & 1 != 0 {
            let number = frame.content.get(3)? >> 6;
            &mut self.shared[usize::from(number)].as_mut()?.1
        } else {
            self.receiving.as_mut()?
        };
        open(direction, frame, buffer)
    }
}

// What a message is, or has.
const VERSION: u16 = 2;
const IS_FOR_ONE: u16 = 1 << 3;
const INSTALL: u16 = 1 << 6;
const WANTS_ANSWER: u16 = 1 << 7;
const HAS_CODE: u16 = 1 << 8;
const IS_SECURE: u16 = 1 << 9;
const HAS_SECRETS: u16 = 1 << 12;

/// Where the parts of a message are.
const FLAGS: usize = 5;
const COUNT: usize = 9;
const RANDOM: usize = 17;
const LAST_PACKET: usize = 65;
const MESSAGE_CODE: usize = 81;
const LENGTH: usize = 97;
const MESSAGE_HEADER: usize = 99;
pub const LONGEST_MESSAGE: usize = 512;

pub type Random = [u8; 32];

/// The three keys that a password and the random numbers of both ends result in.
struct Secrets {
    /// Signs messages.
    signer: Signer,
    /// Encrypts keys in messages.
    wrapper: Cipher,
    /// Encrypts packets.
    packets: Key,
}

impl Secrets {
    fn new(
        password_key: &[u8; 32],
        addresses: [HardwareAddress; 2],
        randoms: [&Random; 2],
    ) -> Self {
        let [a, b] = addresses;
        let [c, d] = randoms;
        let signer = Signer::new(password_key);
        let mut data = [0; 60];
        for (number, part) in (0u8..).zip(data.chunks_mut(20)) {
            part.copy_from_slice(&signer.sign(&[
                b"Pairwise key expansion\0",
                a.min(b).as_slice(),
                a.max(b).as_slice(),
                c.min(d).as_slice(),
                c.max(d).as_slice(),
                &[number],
            ]));
        }
        let part = |i: usize| -> &Key { &data.as_chunks().0[i] };
        Self {
            signer: Signer::new(part(0)),
            wrapper: Cipher::new(part(1)),
            packets: *part(2),
        }
    }

    /// The code for a message, where the place for the code counts as empty.
    fn code(&self, message: &[u8]) -> [u8; 16] {
        let parts = [&message[..MESSAGE_CODE], &[0; 16], &message[LENGTH..]];
        let code = self.signer.sign(&parts);
        *code.first_chunk().expect("it is longer")
    }
}

/// A message about keys that is being put together.
pub struct Message {
    bytes: [u8; LONGEST_MESSAGE],
    length: usize,
}

impl Message {
    fn new(flags: u16, count: u64, random: &Random, data: &[u8]) -> Self {
        let mut bytes = [0; LONGEST_MESSAGE];
        let length = MESSAGE_HEADER + data.len();
        bytes[..2].copy_from_slice(&[1, 3]);
        bytes[2..4].copy_from_slice(&(length as u16 - 4).to_be_bytes());
        bytes[4] = 2; // for keys like ours
        bytes[FLAGS..][..2].copy_from_slice(&(flags | VERSION).to_be_bytes());
        bytes[COUNT..][..8].copy_from_slice(&count.to_be_bytes());
        bytes[RANDOM..][..32].copy_from_slice(random);
        bytes[LENGTH..][..2].copy_from_slice(&(data.len() as u16).to_be_bytes());
        bytes[MESSAGE_HEADER..length].copy_from_slice(data);
        Self { bytes, length }
    }

    fn sign(mut self, secrets: &Secrets) -> Self {
        let code = secrets.code(self.as_slice());
        self.bytes[MESSAGE_CODE..][..16].copy_from_slice(&code);
        self
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

/// Our side of the talk about keys.
pub struct Handshake {
    password_key: [u8; 32],
    /// Our address, and the one of the network.
    addresses: [HardwareAddress; 2],
    /// What the network said about its security before.
    security: ([u8; 64], usize),
    own_random: Random,
    secrets: Option<Secrets>,
    /// The other end counts its messages. Older ones are copies.
    last_count: Option<u64>,
    pub has_answered: bool,
}

impl Handshake {
    pub fn new(
        password_key: [u8; 32],
        addresses: [HardwareAddress; 2],
        security: ([u8; 64], usize),
        own_random: Random,
    ) -> Self {
        Self {
            password_key,
            addresses,
            security,
            own_random,
            secrets: None,
            last_count: None,
            has_answered: false,
        }
    }

    /// Handles a message, and returns the answer to it. Afterwards the keys may
    /// be new, but the answer still has to be sent the old way.
    pub fn handle(&mut self, message: &[u8], keys: &mut Keys) -> Option<Message> {
        let length = usize::from(u16::from_be_bytes(message.get(2..4)?.try_into().ok()?));
        let message = message.get(..length + 4)?;
        let data_length = message.get(LENGTH..MESSAGE_HEADER)?.try_into().ok()?;
        let data_length = usize::from(u16::from_be_bytes(data_length));
        let data = message.get(MESSAGE_HEADER..MESSAGE_HEADER + data_length)?;
        let flags = u16::from_be_bytes([message[FLAGS], message[FLAGS + 1]]);
        let count = u64::from_be_bytes(message[COUNT..][..8].try_into().ok()?);
        let random: Random = message[RANDOM..][..32].try_into().ok()?;
        let is_new = self.last_count.is_none_or(|last| count > last);
        if message[1] != 3 || message[4] != 2 || flags & 7 != VERSION || !is_new {
            return None;
        }
        if flags & WANTS_ANSWER == 0 {
            return None;
        }

        if flags & HAS_CODE == 0 {
            // The first message only has a random number. Anyone could send it, so
            // it cannot change keys that are in use.
            if flags & IS_FOR_ONE == 0 || keys.are_ready() {
                return None;
            }
            let randoms = [&random, &self.own_random];
            let secrets = Secrets::new(&self.password_key, self.addresses, randoms);
            let answer = Message::new(
                IS_FOR_ONE | HAS_CODE,
                count,
                &self.own_random,
                &SECURITY_ELEMENT,
            );
            let answer = answer.sign(&secrets);
            self.secrets = Some(secrets);
            self.has_answered = true;
            return Some(answer);
        }

        // All others prove that the network knows the password.
        let secrets = self.secrets.as_ref()?;
        if !is_same(&secrets.code(message), &message[MESSAGE_CODE..][..16]) {
            return None;
        }
        self.last_count = Some(count);
        if flags & HAS_SECRETS == 0 {
            return None;
        }
        let mut buffer = [0; LONGEST_MESSAGE];
        let buffer = buffer.get_mut(..data.len())?;
        buffer.copy_from_slice(data);
        let data = secrets.wrapper.unwrap(buffer)?;
        let shared = frame::find_element(data, |kind, data| {
            kind == 0xDD && data.starts_with(&[0, 0x0F, 0xAC, 1]) && data.len() == 6 + 16
        })?;
        let shared_key: Key = shared[6..].try_into().ok()?;
        let last: [u8; 8] = message[LAST_PACKET..][..8].try_into().ok()?;
        let last = u64::from_le_bytes(last) & 0xFFFF_FFFF_FFFF;

        let answer = if flags & IS_FOR_ONE != 0 {
            // Someone could have told us before that the network is less secure.
            let (security, length) = &self.security;
            if frame::element(data, frame::SECURITY)? != &security[..*length] {
                return None;
            }
            // The answer may have got lost, and then this comes again. Using the
            // keys from the start again would let others find them out.
            if !keys.are_ready() {
                keys.set_own(&secrets.packets);
            }
            IS_FOR_ONE | HAS_CODE | IS_SECURE
        } else if keys.are_ready() {
            HAS_CODE | IS_SECURE
        } else {
            return None;
        };
        keys.set_shared(shared[4], &shared_key, last);
        Some(Message::new(answer, count, &[0; 32], &[]).sign(secrets))
    }
}

/// The same as `SECURITY`, with its kind and length in front.
const SECURITY_ELEMENT: [u8; 22] = {
    let mut element = [0; 22];
    element[0] = frame::SECURITY;
    element[1] = SECURITY.len() as u8;
    let mut i = 0;
    while i < SECURITY.len() {
        element[2 + i] = SECURITY[i];
        i += 1;
    }
    element
};

/// The other side, for tests.
pub struct TestNetwork {
    password_key: [u8; 32],
    addresses: [HardwareAddress; 2],
    random: Random,
    secrets: Option<Secrets>,
    pub shared_key: (u8, Key),
    pub keys: Keys,
    shared: Option<Direction>,
    count: u64,
}

impl TestNetwork {
    pub fn new(password_key: [u8; 32], addresses: [HardwareAddress; 2]) -> Self {
        Self {
            password_key,
            addresses,
            random: [0x5A; 32],
            secrets: None,
            shared_key: (1, [7; 16]),
            keys: Keys::default(),
            shared: None,
            count: 0,
        }
    }

    pub fn first(&mut self) -> Message {
        self.count += 1;
        Message::new(IS_FOR_ONE | WANTS_ANSWER, self.count, &self.random, &[])
    }

    /// Checks the second message, and makes the third one if it is right.
    pub fn check_second(&mut self, message: &[u8]) -> bool {
        let random: Random = message[RANDOM..][..32].try_into().expect("it has 32 bytes");
        let randoms = [&self.random, &random];
        let secrets = Secrets::new(&self.password_key, self.addresses, randoms);
        let is_right = secrets.code(message) == message[MESSAGE_CODE..][..16]
            && message[MESSAGE_HEADER..] == SECURITY_ELEMENT;
        if is_right {
            self.secrets = Some(secrets);
        }
        is_right
    }

    /// A message with the shared key.
    fn with_key(&mut self, flags: u16, security: &[u8]) -> Message {
        let secrets = self.secrets.as_ref().expect("both know the password");
        let mut data = [0; 8 + 56];
        let mut element = [0; 24];
        element[..8].copy_from_slice(&[0xDD, 22, 0, 0x0F, 0xAC, 1, self.shared_key.0, 0]);
        element[8..].copy_from_slice(&self.shared_key.1);
        let content = &mut data[8..];
        content[..security.len()].copy_from_slice(security);
        content[security.len()..][..24].copy_from_slice(&element);
        // The rest gets filled up like this.
        content[security.len() + 24] = 0xDD;
        let length = 8 + (security.len() + 25).next_multiple_of(8);
        secrets.wrapper.wrap(&mut data[..length]);
        self.count += 1;
        let flags = flags | WANTS_ANSWER | HAS_CODE | IS_SECURE | HAS_SECRETS;
        Message::new(flags, self.count, &self.random, &data[..length]).sign(secrets)
    }

    pub fn third(&mut self) -> Message {
        self.with_key(IS_FOR_ONE | INSTALL, &SECURITY_ELEMENT)
    }

    /// Gives everyone a new shared key.
    pub fn renew(&mut self) -> Message {
        self.shared_key = (self.shared_key.0 ^ 3, [9; 16]);
        self.with_key(0, &[])
    }

    /// Checks the answer to one of the last two, and uses the keys from then on.
    pub fn check_answer(&mut self, message: &[u8]) -> bool {
        let secrets = self.secrets.as_ref().expect("both know the password");
        let is_right = secrets.code(message) == message[MESSAGE_CODE..][..16];
        if is_right {
            if !self.keys.are_ready() {
                self.keys.set_own(&secrets.packets);
            }
            self.shared = Some(Direction::new(&self.shared_key.1, 0));
        }
        is_right
    }

    /// Like `Keys::seal`, for packets to everyone.
    pub fn seal_for_all(&mut self, mut frame: frame::Frame, content: &[&[u8]]) -> frame::Frame {
        let length = frame.as_slice().len();
        frame.add(&[0; COUNTER]);
        for part in content {
            frame.add(part);
        }
        frame.add(&[0; CODE]);
        let shared = self.shared.as_mut().expect("there is a key");
        seal(shared, self.shared_key.0, frame.as_mut_slice(), length);
        frame
    }
}

pub fn self_test() {
    // An example from the standard, with the packet before and after.
    let header = [
        0x08, 0x48, 0xC3, 0x2C, 0x0F, 0xD2, 0xE1, 0x28, 0xA5, 0x7C, 0x50, 0x30, 0xF1, 0x84, 0x44,
        0x08, 0xAB, 0xAE, 0xA5, 0xB8, 0xFC, 0xBA, 0x80, 0x33,
    ];
    let text = [
        0xF8, 0xBA, 0x1A, 0x55, 0xD0, 0x2F, 0x85, 0xAE, 0x96, 0x7B, 0xB6, 0x2F, 0xB6, 0xCD, 0xA8,
        0xEB, 0x7E, 0x78, 0xA0, 0x50,
    ];
    let encrypted = [
        0x0C, 0xE7, 0x00, 0x20, 0x76, 0x97, 0x03, 0xB5, 0xF3, 0xD0, 0xA2, 0xFE, 0x9A, 0x3D, 0xBF,
        0x23, 0x42, 0xA6, 0x43, 0xE4, 0x32, 0x46, 0xE8, 0x0C, 0x3C, 0x04, 0xD0, 0x19, 0x78, 0x45,
        0xCE, 0x0B, 0x16, 0xF9, 0x76, 0x23,
    ];
    let key = 0xC97C_1F67_CE37_1185_514A_8A19_F2BD_D52Fu128.to_be_bytes();
    let count = 0xB503_9776_E70C;
    let mut data = [0; 24 + 8 + 20 + 8];
    data[..24].copy_from_slice(&header);
    data[32..52].copy_from_slice(&text);
    let mut direction = Direction::new(&key, count - 1);
    assert_eq!(seal(&mut direction, 0, &mut data, 24), Some(()));
    assert_eq!(data[24..], encrypted);

    let mut buffer = [0; 100];
    let mut direction = Direction::new(&key, 0);
    data[40] ^= 1;
    let frame = frame::parse(&data).expect("it is fine");
    assert_eq!(open(&mut direction, &frame, &mut buffer), None);
    data[40] ^= 1;
    let frame = frame::parse(&data).expect("it is fine");
    assert_eq!(open(&mut direction, &frame, &mut buffer), Some(20));
    assert_eq!(buffer[..20], text);
    // The same packet does not work twice.
    assert_eq!(open(&mut direction, &frame, &mut buffer), None);

    assert!(is_supported(&SECURITY));
    for (place, value) in [(5, 2), (11, 2), (17, 8), (18, 1 << 6)] {
        let mut other = SECURITY;
        other[place] = value;
        assert!(!is_supported(&other), "{place}");
    }
    for length in 0..SECURITY.len() - 2 {
        assert!(!is_supported(&SECURITY[..length]));
    }
}

//! WireGuard: the encrypted tunnel to one other device. Every two minutes, both ends
//! agree on new keys, so nobody can read old packets later.

use crate::tunnel::noise::{Key, Noise, Pair};
use alloc::vec::Vec;
use uno::tls::blake;
use uno::tls::cipher::{CODE_SIZE, Cipher};

const NAME: &str = "Noise_IKpsk2_25519_ChaChaPoly_BLAKE2s";
const ABOUT: &[u8] = b"WireGuard v1 zx2c4 Jason@zx2c4.com";

// Kinds of messages.
pub const START: u8 = 1;
pub const ANSWER: u8 = 2;
pub const DATA: u8 = 4;

const START_SIZE: usize = 148;
const ANSWER_SIZE: usize = 92;
const DATA_HEADER: usize = 16;

// All times are in milliseconds.
/// When to make new keys, and when old ones are not good any more.
const RENEW: u64 = 120_000;
const TOO_OLD: u64 = 180_000;
/// How long to wait for an answer before asking again, and when to give up.
const ASK_AGAIN: u64 = 5_000;
const GIVE_UP: u64 = 90_000;
/// The other end hears from us this soon after it has sent something.
const ALIVE: u64 = 10_000;

/// A time that only goes up, in the way that WireGuard writes it.
pub type Stamp = [u8; 12];

pub fn stamp(milliseconds_since_1970: u64) -> Stamp {
    let mut stamp = [0; 12];
    let seconds = (1 << 62) + 10 + milliseconds_since_1970 / 1000;
    stamp[..8].copy_from_slice(&u64::to_be_bytes(seconds));
    let rest = (milliseconds_since_1970 % 1000) as u32 * 1_000_000;
    stamp[8..].copy_from_slice(&rest.to_be_bytes());
    stamp
}

/// Two keys that both ends have agreed on.
struct Session {
    sending: Cipher,
    receiving: Cipher,
    own: u32,
    other: u32,
    sent: u64,
    seen: Seen,
    since: u64,
    /// We have asked for it, so it is up to us to make the next one.
    is_ours: bool,
}

/// Which packets have come in already. They may change places on the way, but none may
/// come twice.
#[derive(Default)]
struct Seen {
    highest: u64,
    /// One bit for each of the last ones, with the highest in the lowest bit.
    bits: [u64; 16],
}

impl Seen {
    const MOST: u64 = 16 * 64;

    /// Is this one new? Then it is not any more.
    fn add(&mut self, number: u64) -> bool {
        // They count from zero, but nothing has come in before the first one.
        let number = number + 1;
        if number > self.highest {
            for skipped in self.highest + 1..=number.min(self.highest + Self::MOST) {
                self.set(skipped, false);
            }
            self.highest = number;
        } else if self.highest - number >= Self::MOST || self.has(number) {
            return false;
        }
        self.set(number, true);
        true
    }

    fn place(number: u64) -> (usize, u64) {
        let place = number % Self::MOST;
        ((place / 64) as usize, 1 << (place % 64))
    }

    fn has(&self, number: u64) -> bool {
        let (word, bit) = Self::place(number);
        self.bits[word] & bit != 0
    }

    fn set(&mut self, number: u64, value: bool) {
        let (word, bit) = Self::place(number);
        self.bits[word] &= !bit;
        self.bits[word] |= if value { bit } else { 0 };
    }
}

/// We have asked for new keys.
struct Asked {
    noise: Noise,
    own: Pair,
    number: u32,
    at: u64,
}

#[derive(Default)]
pub struct Tunnel {
    current: Option<Session>,
    /// Packets with these keys can still be on the way.
    previous: Option<Session>,
    /// The other end has asked for these, but not used them yet.
    next: Option<Session>,
    asked: Option<Asked>,
    /// When we started to ask, until there is an answer.
    asking_since: Option<u64>,
    newest: Stamp,
    /// When something came in that needs an answer of any kind.
    must_answer: Option<u64>,
    /// When we sent something that needs one.
    wants_answer: Option<u64>,
}

/// What a device says that wants to have a tunnel.
pub struct Start {
    pub other: Key,
    stamp: Stamp,
    noise: Noise,
    ephemeral: Key,
    number: u32,
}

fn new_number() -> u32 {
    uno::random_number() as u32
}

/// The code at the end that shows that someone knows our public key.
fn add_code(message: &mut Vec<u8>, other: &Key) {
    let key = blake::hash(&[b"mac1----", other]);
    let code = blake::code(&key, message);
    message.extend_from_slice(&code);
    // The place for a second code, which only busy devices ask for.
    message.extend_from_slice(&[0; 16]);
}

fn has_code(message: &[u8], own: &Key) -> bool {
    let key = blake::hash(&[b"mac1----", own]);
    let (content, codes) = message.split_at(message.len() - 32);
    blake::code(&key, content) == codes[..16]
}

/// Reads the first message of a tunnel, with our keys.
pub fn read_start(own: &Pair, message: &[u8]) -> Option<Start> {
    if message.len() != START_SIZE || !has_code(message, &own.public) {
        return None;
    }
    let ephemeral = *message[8..].first_chunk::<32>()?;
    let mut noise = Noise::new(NAME, ABOUT, &own.public);
    noise.add(&ephemeral);
    noise.mix(&ephemeral);
    let cipher = noise.mix_keys(&own.secret, &ephemeral)?;
    let other = noise.open(&cipher, &message[40..88])?;
    let other = *other.first_chunk::<32>()?;
    let cipher = noise.mix_keys(&own.secret, &other)?;
    let stamp = noise.open(&cipher, &message[88..116])?;
    Some(Start {
        other,
        stamp: *stamp.first_chunk()?,
        noise,
        ephemeral,
        number: u32::from_le_bytes(*message[4..].first_chunk()?),
    })
}

/// The number that a message is for, which only one tunnel has.
pub fn number_of(message: &[u8]) -> Option<u32> {
    let place = if message.first() == Some(&ANSWER) {
        8
    } else {
        4
    };
    Some(u32::from_le_bytes(*message.get(place..)?.first_chunk()?))
}

impl Tunnel {
    fn sessions(&self) -> impl Iterator<Item = &Session> {
        [&self.current, &self.previous, &self.next]
            .into_iter()
            .flatten()
    }

    pub fn has_number(&self, number: u32) -> bool {
        self.asked
            .as_ref()
            .is_some_and(|asked| asked.number == number)
            || self.sessions().any(|session| session.own == number)
    }

    /// Are there keys that still work?
    pub fn is_open(&self, now: u64) -> bool {
        let current = self.current.as_ref();
        current.is_some_and(|session| now - session.since < TOO_OLD)
    }

    /// Asks for a tunnel, unless we just did. Returns the message.
    pub fn ask(&mut self, own: &Pair, other: &Key, now: u64, stamp: Stamp) -> Option<Vec<u8>> {
        let is_waiting = |asked: &Asked| now - asked.at < ASK_AGAIN;
        if self.asked.as_ref().is_some_and(is_waiting) {
            return None;
        }
        self.asking_since.get_or_insert(now);
        let ephemeral = Pair::new();
        let number = new_number();
        let mut noise = Noise::new(NAME, ABOUT, other);
        let mut message = Vec::with_capacity(START_SIZE);
        message.extend_from_slice(&[START, 0, 0, 0]);
        message.extend_from_slice(&number.to_le_bytes());
        message.extend_from_slice(&ephemeral.public);
        noise.add(&ephemeral.public);
        noise.mix(&ephemeral.public);
        let cipher = noise.mix_keys(&ephemeral.secret, other)?;
        message.extend_from_slice(&noise.seal(&cipher, &own.public));
        let cipher = noise.mix_keys(&own.secret, other)?;
        message.extend_from_slice(&noise.seal(&cipher, &stamp));
        add_code(&mut message, other);
        self.asked = Some(Asked {
            noise,
            own: ephemeral,
            number,
            at: now,
        });
        Some(message)
    }

    /// Answers the other end. Someone who repeats an old message gets nothing.
    pub fn answer(&mut self, start: Start, now: u64) -> Option<Vec<u8>> {
        if start.stamp <= self.newest {
            return None;
        }
        let own = Pair::new();
        let number = new_number();
        let mut noise = start.noise;
        let mut message = Vec::with_capacity(ANSWER_SIZE);
        message.extend_from_slice(&[ANSWER, 0, 0, 0]);
        message.extend_from_slice(&number.to_le_bytes());
        message.extend_from_slice(&start.number.to_le_bytes());
        message.extend_from_slice(&own.public);
        noise.add(&own.public);
        noise.mix(&own.public);
        noise.mix_keys(&own.secret, &start.ephemeral)?;
        noise.mix_keys(&own.secret, &start.other)?;
        let cipher = noise.mix_shared();
        message.extend_from_slice(&noise.seal(&cipher, &[]));
        add_code(&mut message, &start.other);
        self.newest = start.stamp;
        let [receiving, sending] = noise.finish();
        self.next = Some(Session {
            sending,
            receiving,
            own: number,
            other: start.number,
            sent: 0,
            seen: Seen::default(),
            since: now,
            is_ours: false,
        });
        Some(message)
    }

    /// Reads the answer of the other end. Returns whether there is a tunnel now.
    pub fn finish(&mut self, own: &Pair, message: &[u8], now: u64) -> bool {
        self.try_finish(own, message, now).is_some()
    }

    fn try_finish(&mut self, own: &Pair, message: &[u8], now: u64) -> Option<()> {
        if message.len() != ANSWER_SIZE || !has_code(message, &own.public) {
            return None;
        }
        let asked = self.asked.as_ref()?;
        if number_of(message) != Some(asked.number) {
            return None;
        }
        let mut noise = asked.noise.clone();
        let other = message[12..].first_chunk::<32>()?;
        noise.add(other);
        noise.mix(other);
        noise.mix_keys(&asked.own.secret, other)?;
        noise.mix_keys(&own.secret, other)?;
        let cipher = noise.mix_shared();
        noise.open(&cipher, &message[44..60])?;
        let [sending, receiving] = noise.finish();
        let session = Session {
            sending,
            receiving,
            own: asked.number,
            other: u32::from_le_bytes(*message[4..].first_chunk()?),
            sent: 0,
            seen: Seen::default(),
            since: now,
            is_ours: true,
        };
        self.previous = self.current.replace(session);
        (self.asked, self.asking_since) = (None, None);
        (self.wants_answer, self.must_answer) = (None, None);
        Some(())
    }

    /// Encrypts a packet, if there is a tunnel. Without anything in it, it only shows
    /// that we are still there.
    pub fn seal(&mut self, packet: &[u8], now: u64) -> Option<Vec<u8>> {
        let session = self.current.as_mut()?;
        if now - session.since >= TOO_OLD {
            return None;
        }
        let mut message = Vec::with_capacity(DATA_HEADER + packet.len() + 16 + CODE_SIZE);
        message.extend_from_slice(&[DATA, 0, 0, 0]);
        message.extend_from_slice(&session.other.to_le_bytes());
        message.extend_from_slice(&session.sent.to_le_bytes());
        message.extend_from_slice(packet);
        // Nobody has to know how long it is exactly.
        let size = packet.len().next_multiple_of(16);
        message.resize(DATA_HEADER + size, 0);
        let number = number(session.sent);
        session.sent += 1;
        let code = session
            .sending
            .seal(&number, &[], &mut message[DATA_HEADER..]);
        message.extend_from_slice(&code);
        self.must_answer = None;
        if !packet.is_empty() {
            self.wants_answer.get_or_insert(now);
        }
        Some(message)
    }

    /// Decrypts a packet. What is after its end is only there to fill it up.
    pub fn open(&mut self, message: &[u8], now: u64) -> Option<Vec<u8>> {
        let number = number_of(message)?;
        let data = self.decrypt(number, message, now)?;
        if self.next.as_ref().is_some_and(|next| next.own == number) {
            // Now it is clear that the other end has them as well.
            self.previous = self.current.take();
            self.current = self.next.take();
            (self.asked, self.asking_since) = (None, None);
        }
        self.wants_answer = None;
        if !data.is_empty() {
            self.must_answer.get_or_insert(now);
        }
        Some(data)
    }

    fn decrypt(&mut self, number_here: u32, message: &[u8], now: u64) -> Option<Vec<u8>> {
        let count = u64::from_le_bytes(*message.get(8..)?.first_chunk()?);
        let sealed = message.get(DATA_HEADER..)?;
        let (data, code) = sealed.split_at_checked(sealed.len().checked_sub(CODE_SIZE)?)?;
        let all = [&mut self.current, &mut self.previous, &mut self.next];
        let mut all = all.into_iter().flatten();
        let session = all.find(|session| session.own == number_here)?;
        if now - session.since >= TOO_OLD || count >= u64::MAX - Seen::MOST {
            return None;
        }
        let mut data = data.to_vec();
        if !session.receiving.open(&number(count), &[], &mut data, code) {
            return None;
        }
        session.seen.add(count).then_some(data)
    }

    /// Does the other end have to hear from us, because it has sent something?
    pub fn must_answer(&self, now: u64) -> bool {
        self.must_answer.is_some_and(|since| now - since >= ALIVE)
    }

    /// Is it time to ask for new keys?
    pub fn must_ask(&mut self, now: u64) -> bool {
        if self
            .asking_since
            .is_some_and(|since| now - since >= GIVE_UP)
        {
            (self.asked, self.asking_since) = (None, None);
            self.wants_answer = None;
            return false;
        }
        let is_quiet = |since| now - since >= ALIVE + ASK_AGAIN;
        let is_old = self.current.as_ref().is_some_and(|session| {
            session.is_ours && now - session.since >= RENEW && session.sent > 0
        });
        // Old keys only matter while someone still uses the tunnel.
        self.asking_since.is_some()
            || self.wants_answer.is_some_and(is_quiet)
            || is_old && self.wants_answer.is_some()
    }

    /// Forgets keys that nobody may use any more.
    pub fn forget_old(&mut self, now: u64) {
        for session in [&mut self.current, &mut self.previous, &mut self.next] {
            session.take_if(|session| now - session.since >= TOO_OLD);
        }
    }

    pub fn is_asking(&self) -> bool {
        self.asking_since.is_some()
    }
}

/// These count up with their lowest byte first.
fn number(count: u64) -> [u8; 12] {
    let mut number = [0; 12];
    number[4..].copy_from_slice(&count.to_le_bytes());
    number
}

pub fn self_test() {
    let mut seen = Seen::default();
    for (number, is_new) in [
        (0, true),
        (0, false),
        (5, true),
        (3, true),
        (3, false),
        (2000, true),
        (5, false),
        (1500, true),
        (1999, true),
        (2000, false),
    ] {
        assert_eq!(seen.add(number), is_new, "{number}");
    }

    let (one, two) = (Pair::new(), Pair::new());
    let (mut first, mut second) = (Tunnel::default(), Tunnel::default());
    let hello = first
        .ask(&one, &two.public, 0, stamp(1000))
        .expect("it is new");
    assert!(first.ask(&one, &two.public, 100, stamp(1100)).is_none());
    assert!(read_start(&one, &hello).is_none());
    let start = read_start(&two, &hello).expect("it is for this one");
    assert_eq!(start.other, one.public);
    let answer = second.answer(start, 0).expect("it is new");
    // The same message again is not from the one who made it.
    let again = read_start(&two, &hello).expect("it still makes sense");
    assert!(second.answer(again, 0).is_none());
    // Only whoever has asked may send first.
    assert!(second.seal(b"early", 0).is_none());
    assert!(first.finish(&one, &answer, 0));
    let packet = first.seal(b"a packet", 0).expect("there is a tunnel");
    let mut wrong = packet.clone();
    wrong[20] ^= 1;
    assert_eq!(second.open(&wrong, 0), None);
    let data = second.open(&packet, 0).expect("it is fine");
    assert_eq!(&data, b"a packet\0\0\0\0\0\0\0\0");
    assert_eq!(second.open(&packet, 0), None);
    let packet = second.seal(b"", 0).expect("there is a tunnel");
    assert_eq!(first.open(&packet, 0).as_deref(), Some(&[][..]));
    assert!(first.seal(b"late", TOO_OLD).is_none());
}

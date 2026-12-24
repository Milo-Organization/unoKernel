//! Sealed boxes: messages that only one other device can read, and that must have come
//! from us. They use X25519, XSalsa20 and Poly1305, like those of NaCl.

use super::aes::is_same;
use super::cipher::{CODE_SIZE, Poly1305, mix};
use super::exchange::exchange;

pub const NUMBER_SIZE: usize = 24;

/// What two devices share. Making it takes much longer than using it.
#[derive(Clone)]
pub struct BoxKey([u8; 32]);

impl BoxKey {
    pub fn new(own_secret: &[u8; 32], other: &[u8; 32]) -> Self {
        let shared = exchange(own_secret, other);
        Self(short_block(&shared, &[0; 16]))
    }

    /// Encrypts a message, and returns the code that belongs in front of it. Each
    /// `number` may only be used once, so it should be random.
    pub fn seal(&self, number: &[u8; NUMBER_SIZE], message: &mut [u8]) -> [u8; CODE_SIZE] {
        let first = self.first_block(number);
        self.apply(number, &first, message);
        code(&first, message)
    }

    /// Decrypts a message, unless someone has changed it.
    pub fn open(&self, number: &[u8; NUMBER_SIZE], message: &mut [u8], expected: &[u8]) -> bool {
        let first = self.first_block(number);
        let is_right = is_same(&code(&first, message), expected);
        if is_right {
            self.apply(number, &first, message);
        }
        is_right
    }

    fn first_block(&self, number: &[u8; NUMBER_SIZE]) -> [u8; 64] {
        self.block(number, 0)
    }

    fn block(&self, number: &[u8; NUMBER_SIZE], count: u64) -> [u8; 64] {
        let (start, end) = number.split_first_chunk::<16>().expect("it is longer");
        let key = short_block(&self.0, start);
        let mut place = [0; 16];
        place[..8].copy_from_slice(end);
        place[8..].copy_from_slice(&count.to_le_bytes());
        let first = words(&key, &place);
        let now = mix_words(first);
        let mut block = [0; 64];
        for (i, bytes) in block.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *bytes = now[i].wrapping_add(first[i]).to_le_bytes();
        }
        block
    }

    /// The first half of the first block is the key for the code, and the message starts
    /// after that.
    fn apply(&self, number: &[u8; NUMBER_SIZE], first: &[u8; 64], data: &mut [u8]) {
        let (start, rest) = data.split_at_mut(data.len().min(32));
        mix(start, &first[32..]);
        for (part, count) in rest.chunks_mut(64).zip(1..) {
            mix(part, &self.block(number, count));
        }
    }
}

fn code(first: &[u8; 64], data: &[u8]) -> [u8; CODE_SIZE] {
    let keys = first.as_chunks::<16>().0;
    let mut code = Poly1305::new(&keys[0]);
    code.add(data);
    code.finish(&keys[1])
}

/// Puts the key and the place into the grid that Salsa20 mixes.
fn words(key: &[u8; 32], place: &[u8; 16]) -> [u32; 16] {
    let key: [u32; 8] = core::array::from_fn(|i| u32::from_le_bytes(key.as_chunks().0[i]));
    let place: [u32; 4] = core::array::from_fn(|i| u32::from_le_bytes(place.as_chunks().0[i]));
    let mut words = [0; 16];
    // "expand 32-byte k"
    for (i, word) in [0x6170_7865, 0x3320_646E, 0x7962_2D32, 0x6B20_6574]
        .into_iter()
        .enumerate()
    {
        words[i * 5] = word;
    }
    words[1..5].copy_from_slice(&key[..4]);
    words[6..10].copy_from_slice(&place);
    words[11..15].copy_from_slice(&key[4..]);
    words
}

fn mix_words(mut words: [u32; 16]) -> [u32; 16] {
    let mut quarter = |a: usize, b: usize, c: usize, d: usize| {
        for (to, one, two, left) in [(b, a, d, 7), (c, b, a, 9), (d, c, b, 13), (a, d, c, 18)] {
            words[to] ^= words[one].wrapping_add(words[two]).rotate_left(left);
        }
    };
    for _ in 0..10 {
        for i in 0..4 {
            quarter(i * 5, (i * 5 + 4) % 16, (i * 5 + 8) % 16, (i * 5 + 12) % 16);
        }
        for i in 0..4 {
            let row = i * 4;
            quarter(
                row + i,
                row + (i + 1) % 4,
                row + (i + 2) % 4,
                row + (i + 3) % 4,
            );
        }
    }
    words
}

/// HSalsa20, which makes a new key from another one and a number.
fn short_block(key: &[u8; 32], place: &[u8; 16]) -> [u8; 32] {
    let words = mix_words(words(key, place));
    let mut result = [0; 32];
    for (i, from) in [0, 5, 10, 15, 6, 7, 8, 9].into_iter().enumerate() {
        result.as_chunks_mut::<4>().0[i] = words[from].to_le_bytes();
    }
    result
}

pub(super) fn self_test() {
    // The example from the description of NaCl.
    let own = hex("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
    let other = hex("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f");
    let number: [u8; 24] = hex("69696ee955b62b73cd62bda875fc73d68219e0036b7a0b37");
    let key = BoxKey::new(&own, &other);
    let start: [u8; 32] = hex("1b27556473e985d462cd51197a9a46c76009549eac6474f206c4ee0844f68389");
    assert_eq!(key.0, start);
    let message: [u8; 131] = hex(
        "be075fc53c81f2d5cf141316ebeb0c7b5228c52a4c62cbd44b66849b64244ffce5ecbaaf33bd751a\
         1ac728d45e6c61296cdc3c01233561f41db66cce314adb310e3be8250c46f06dceea3a7fa1348057\
         e2f6556ad6b1318a024a838f21af1fde048977eb48f59ffd4924ca1c60902e52f0a089bc76897040\
         e082f937763848645e0705",
    );
    let mut data = message;
    let code = key.seal(&number, &mut data);
    assert_eq!(code, hex("f3ffc7703f9400e52a7dfb4b3d3305d9"));
    assert!(data != message && key.open(&number, &mut data, &code));
    assert_eq!(data, message);
    data[50] ^= 1;
    assert!(!key.open(&number, &mut data, &code));
}

fn hex<const N: usize>(text: &str) -> [u8; N] {
    let digit = |place: usize| {
        let digit = char::from(text.as_bytes()[place]).to_digit(16);
        digit.expect("it is a digit") as u8
    };
    core::array::from_fn(|i| digit(2 * i) << 4 | digit(2 * i + 1))
}

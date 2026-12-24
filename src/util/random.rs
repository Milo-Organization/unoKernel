//! Random numbers that nobody can guess, for keys and everything else that has to
//! stay secret.
//!
//! They come from the cipher ChaCha20. Its key starts out with everything that is
//! different each time, and changes after every use. So even someone who sees all
//! of the kernel's memory cannot tell what earlier numbers were.

use super::sha1;
use super::sync::SpinLock;
use crate::boot::firmware;
use crate::cpu::{self, timer};

const KEY_SIZE: usize = 32;
const BLOCK_SIZE: usize = 64;

struct Source {
    key: [u8; KEY_SIZE],
    is_ready: bool,
    /// When it last mixed something new into the key, in milliseconds.
    refreshed: u64,
}

static SOURCE: SpinLock<Source> = SpinLock::new(Source {
    key: [0; KEY_SIZE],
    is_ready: false,
    refreshed: 0,
});

/// One block of the cipher, for a number of zero. The key is only ever used for
/// one stream, so it does not need one.
fn chacha20(key: &[u8; KEY_SIZE], counter: u64) -> [u8; BLOCK_SIZE] {
    let word = |i: usize| u32::from_le_bytes([key[i], key[i + 1], key[i + 2], key[i + 3]]);
    let mut start = [0; 16];
    start[..4].copy_from_slice(&[0x6170_7865, 0x3320_646E, 0x7962_2D32, 0x6B20_6574]);
    for i in 0..8 {
        start[4 + i] = word(i * 4);
    }
    (start[12], start[13]) = (counter as u32, (counter >> 32) as u32);

    let mut state: [u32; 16] = start;
    let mut mix = |a: usize, b: usize, c: usize, d: usize| {
        for [first, second] in [[16, 12], [8, 7]] {
            state[a] = state[a].wrapping_add(state[b]);
            state[d] = (state[d] ^ state[a]).rotate_left(first);
            state[c] = state[c].wrapping_add(state[d]);
            state[b] = (state[b] ^ state[c]).rotate_left(second);
        }
    };
    for _ in 0..10 {
        for i in 0..4 {
            mix(i, 4 + i, 8 + i, 12 + i);
        }
        for i in 0..4 {
            mix(i, 4 + (i + 1) % 4, 8 + (i + 2) % 4, 12 + (i + 3) % 4);
        }
    }
    let mut block = [0; BLOCK_SIZE];
    for (bytes, (a, b)) in block.chunks_mut(4).zip(state.into_iter().zip(start)) {
        bytes.copy_from_slice(&a.wrapping_add(b).to_le_bytes());
    }
    block
}

impl Source {
    /// Changes the key in a way that depends on both the old one and the data.
    fn add(&mut self, data: &[u8]) {
        let signer = sha1::Signer::new(&self.key);
        let mut key = [0; KEY_SIZE];
        for (number, part) in (0u8..).zip(key.chunks_mut(sha1::SIZE)) {
            part.copy_from_slice(&signer.sign(&[&[number], data])[..part.len()]);
        }
        self.key = key;
    }

    fn start(&mut self) {
        // Small differences in how long this takes add up, for processors that
        // cannot make random numbers.
        for _ in 0..256 {
            let before = timer::microseconds();
            while timer::microseconds() == before {}
            self.add(&timer::ticks().to_le_bytes());
            self.add(&cpu::random_number().unwrap_or(0).to_le_bytes());
        }
        let time = firmware::time().and_then(|time| time.seconds());
        self.add(&time.unwrap_or(0).to_le_bytes());
        self.is_ready = true;
    }

    fn fill(&mut self, buffer: &mut [u8]) {
        let blocks = buffer.chunks_mut(BLOCK_SIZE);
        for (counter, part) in (1..).zip(blocks) {
            part.copy_from_slice(&chacha20(&self.key, counter)[..part.len()]);
        }
        let next = chacha20(&self.key, 0);
        self.key.copy_from_slice(&next[..KEY_SIZE]);
    }
}

/// Fills a buffer with random bytes.
pub fn fill(buffer: &mut [u8]) {
    /// How often to add something new, in milliseconds.
    const REFRESH: u64 = 10_000;

    let mut source = SOURCE.lock();
    let now = timer::milliseconds();
    if !source.is_ready {
        source.start();
    } else if now - source.refreshed >= REFRESH {
        source.refreshed = now;
        source.add(&timer::ticks().to_le_bytes());
        source.add(&cpu::random_number().unwrap_or(0).to_le_bytes());
    }
    source.fill(buffer);
}

pub fn number() -> u64 {
    let mut bytes = [0; 8];
    fill(&mut bytes);
    u64::from_le_bytes(bytes)
}

pub fn self_test() {
    // From RFC 8439, appendix A.1: the first two blocks for a key of zeros.
    let first = chacha20(&[0; KEY_SIZE], 0);
    assert_eq!(first[..8], [0x76, 0xB8, 0xE0, 0xAD, 0xA0, 0xF1, 0x3D, 0x90]);
    assert_eq!(first[60..], [0xB2, 0xEE, 0x65, 0x86]);
    let second = chacha20(&[0; KEY_SIZE], 1);
    assert_eq!(
        second[..8],
        [0x9F, 0x07, 0xE7, 0xBE, 0x55, 0x51, 0x38, 0x7A]
    );

    let mut bytes = [0; 1000];
    fill(&mut bytes);
    let ones: u32 = bytes.iter().map(|byte| byte.count_ones()).sum();
    assert!((3700..4300).contains(&ones), "{ones} of 8000 bits");
    let mut numbers = [0; 100];
    numbers.fill_with(number);
    numbers.sort_unstable();
    assert!(numbers.is_sorted_by(|a, b| a < b), "no number comes twice");
}

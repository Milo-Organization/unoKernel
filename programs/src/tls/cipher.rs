//! The two ciphers for the data: ChaCha20 with Poly1305, and AES with GCM. Both
//! notice if anyone has changed the data on its way.

use super::aes::{self, is_same};

pub const CODE_SIZE: usize = 16;

pub enum Cipher {
    ChaCha([u32; 8]),
    Aes {
        cipher: aes::Cipher,
        /// What the code multiplies with.
        factor: u128,
    },
}

impl Cipher {
    pub fn cha_cha(key: &[u8; 32]) -> Self {
        Self::ChaCha(core::array::from_fn(|i| {
            u32::from_le_bytes(key.as_chunks().0[i])
        }))
    }

    pub fn aes(key: &[u8; 16]) -> Self {
        let cipher = aes::Cipher::new(key);
        let mut zero = [0; 16];
        cipher.encrypt(&mut zero);
        Self::Aes {
            cipher,
            factor: u128::from_be_bytes(zero),
        }
    }

    /// Encrypts the data, and returns the code for it and the header. Each
    /// `number` may only be used once with the same key.
    pub fn seal(&self, number: &[u8; 12], header: &[u8], data: &mut [u8]) -> [u8; CODE_SIZE] {
        self.apply(number, data);
        self.code(number, header, data)
    }

    /// Decrypts the data, unless something is wrong with it or the header.
    pub fn open(&self, number: &[u8; 12], header: &[u8], data: &mut [u8], code: &[u8]) -> bool {
        let is_right = is_same(&self.code(number, header, data), code);
        if is_right {
            self.apply(number, data);
        }
        is_right
    }

    fn apply(&self, number: &[u8; 12], data: &mut [u8]) {
        match self {
            Self::ChaCha(key) => {
                for (block, count) in data.chunks_mut(64).zip(1..) {
                    mix(block, &cha_cha_block(key, count, number));
                }
            }
            Self::Aes { cipher, .. } => {
                for (block, count) in data.chunks_mut(16).zip(2..) {
                    mix(block, &aes_block(cipher, count, number));
                }
            }
        }
    }

    fn code(&self, number: &[u8; 12], header: &[u8], data: &[u8]) -> [u8; CODE_SIZE] {
        let lengths = [header.len() as u64, data.len() as u64];
        match self {
            Self::ChaCha(key) => {
                let block = cha_cha_block(key, 0, number);
                let mut code = Poly1305::new(&block.as_chunks().0[0]);
                code.add_padded(header);
                code.add_padded(data);
                let lengths = lengths.map(u64::to_le_bytes);
                code.add_padded(lengths.as_flattened());
                code.finish(&block.as_chunks().0[1])
            }
            Self::Aes { cipher, factor } => {
                let mut code = 0;
                let lengths = lengths.map(|length| (length * 8).to_be_bytes());
                for part in [header, data, lengths.as_flattened()] {
                    for chunk in part.chunks(16) {
                        let mut block = [0; 16];
                        block[..chunk.len()].copy_from_slice(chunk);
                        code = multiply(code ^ u128::from_be_bytes(block), *factor);
                    }
                }
                let mut code = code.to_be_bytes();
                mix(&mut code, &aes_block(cipher, 1, number));
                code
            }
        }
    }
}

pub(super) fn mix(data: &mut [u8], with: &[u8]) {
    for (byte, with) in data.iter_mut().zip(with) {
        *byte ^= with;
    }
}

fn cha_cha_block(key: &[u32; 8], count: u32, number: &[u8; 12]) -> [u8; 64] {
    let mut start = [0; 16];
    // "expand 32-byte k"
    start[..4].copy_from_slice(&[0x6170_7865, 0x3320_646E, 0x7962_2D32, 0x6B20_6574]);
    start[4..12].copy_from_slice(key);
    start[12] = count;
    for (word, bytes) in start[13..].iter_mut().zip(number.as_chunks::<4>().0) {
        *word = u32::from_le_bytes(*bytes);
    }
    let mut now = start;
    let mut quarter = |a: usize, b: usize, c: usize, d: usize| {
        for (left, right) in [(16, 12), (8, 7)] {
            now[a] = now[a].wrapping_add(now[b]);
            now[d] = (now[d] ^ now[a]).rotate_left(left);
            now[c] = now[c].wrapping_add(now[d]);
            now[b] = (now[b] ^ now[c]).rotate_left(right);
        }
    };
    for _ in 0..10 {
        for i in 0..4 {
            quarter(i, i + 4, i + 8, i + 12);
        }
        for i in 0..4 {
            quarter(i, 4 + (i + 1) % 4, 8 + (i + 2) % 4, 12 + (i + 3) % 4);
        }
    }
    let mut block = [0; 64];
    for (i, bytes) in block.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *bytes = now[i].wrapping_add(start[i]).to_le_bytes();
    }
    block
}

fn aes_block(cipher: &aes::Cipher, count: u32, number: &[u8; 12]) -> [u8; 16] {
    let mut block = [0; 16];
    block[..12].copy_from_slice(number);
    block[12..].copy_from_slice(&count.to_be_bytes());
    cipher.encrypt(&mut block);
    block
}

/// Multiplies in the numbers that GCM uses, where the highest bit is the
/// smallest. It takes the same time for all numbers.
fn multiply(a: u128, mut b: u128) -> u128 {
    let mut result = 0;
    for bit in (0..128).rev() {
        result ^= b & 0u128.wrapping_sub(a >> bit & 1);
        b = (b >> 1) ^ (0xE1 << 120 & 0u128.wrapping_sub(b & 1));
    }
    result
}

/// Calculates with numbers up to 2^130 - 5. They are in three parts of 44, 44 and
/// 42 bits.
pub(super) struct Poly1305 {
    factor: [u64; 3],
    sum: [u64; 3],
}

const LOW_44: u64 = (1 << 44) - 1;
const LOW_42: u64 = (1 << 42) - 1;

impl Poly1305 {
    pub fn new(key: &[u8; 16]) -> Self {
        let key = u128::from_le_bytes(*key) & 0x0FFF_FFFC_0FFF_FFFC_0FFF_FFFC_0FFF_FFFF;
        Self {
            factor: split(key),
            sum: [0; 3],
        }
    }

    /// Adds zeros at the end, up to a whole block.
    fn add_padded(&mut self, data: &[u8]) {
        for chunk in data.chunks(16) {
            let mut block = [0; 16];
            block[..chunk.len()].copy_from_slice(chunk);
            let [a, b, c] = split(u128::from_le_bytes(block));
            self.sum[0] += a;
            self.sum[1] += b;
            self.sum[2] += c | 1 << 40;
            self.multiply();
        }
    }

    /// Adds the end of the data, where a one marks how long the last block is.
    pub fn add(&mut self, data: &[u8]) {
        let (blocks, rest) = data.as_chunks::<16>();
        self.add_padded(blocks.as_flattened());
        if !rest.is_empty() {
            let mut block = [0; 16];
            block[..rest.len()].copy_from_slice(rest);
            block[rest.len()] = 1;
            let parts = split(u128::from_le_bytes(block));
            for (sum, part) in self.sum.iter_mut().zip(parts) {
                *sum += part;
            }
            self.multiply();
        }
    }

    fn multiply(&mut self) {
        let [a, b, c] = self.sum.map(u128::from);
        let [x, y, z] = self.factor.map(u128::from);
        // What is above 2^130 comes back at the bottom, five times.
        let first = a * x + 20 * (b * z + c * y);
        let second = a * y + b * x + 20 * c * z + (first >> 44);
        let third = a * z + b * y + c * x + (second >> 44);
        let low = (first as u64 & LOW_44) + (third >> 42) as u64 * 5;
        self.sum = [
            low & LOW_44,
            (second as u64 & LOW_44) + (low >> 44),
            third as u64 & LOW_42,
        ];
    }

    pub fn finish(mut self, last: &[u8; 16]) -> [u8; 16] {
        for _ in 0..2 {
            self.sum[1] += self.sum[0] >> 44;
            self.sum[2] += self.sum[1] >> 44;
            self.sum[0] = (self.sum[0] & LOW_44) + (self.sum[2] >> 42) * 5;
            self.sum[1] &= LOW_44;
            self.sum[2] &= LOW_42;
        }
        self.sum[1] += self.sum[0] >> 44;
        self.sum[0] &= LOW_44;
        // It can still be a little too large. If adding five reaches 2^130, that
        // is the right one.
        let [a, b, c] = self.sum;
        let low = a + 5;
        let middle = b + (low >> 44);
        let high = c + (middle >> 44);
        let is_large = 0u64.wrapping_sub(high >> 42);
        let pick = |small: u64, large: u64| u128::from(small & !is_large | large & is_large);
        let number =
            pick(a, low & LOW_44) | pick(b, middle & LOW_44) << 44 | pick(c, high & LOW_42) << 88;
        number
            .wrapping_add(u128::from_le_bytes(*last))
            .to_le_bytes()
    }
}

fn split(number: u128) -> [u64; 3] {
    [
        number as u64 & LOW_44,
        (number >> 44) as u64 & LOW_44,
        (number >> 88) as u64,
    ]
}

//! The checksum SHA-1, and what WPA2 makes out of it: codes that only someone
//! with the key can make, and keys from passwords.

pub const SIZE: usize = 20;
const BLOCK: usize = 64;

#[derive(Clone)]
pub struct Sha1 {
    state: [u32; 5],
    block: [u8; BLOCK],
    length: u64,
}

impl Sha1 {
    pub const fn new() -> Self {
        Self {
            state: [
                0x6745_2301,
                0xEFCD_AB89,
                0x98BA_DCFE,
                0x1032_5476,
                0xC3D2_E1F0,
            ],
            block: [0; BLOCK],
            length: 0,
        }
    }

    pub fn add(&mut self, data: &[u8]) {
        for &byte in data {
            let place = (self.length % BLOCK as u64) as usize;
            self.block[place] = byte;
            self.length += 1;
            if place == BLOCK - 1 {
                self.mix();
            }
        }
    }

    fn mix(&mut self) {
        let mut words = [0u32; 80];
        for (word, bytes) in words.iter_mut().zip(self.block.as_chunks().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for i in 16..80 {
            let word = words[i - 3] ^ words[i - 8] ^ words[i - 14] ^ words[i - 16];
            words[i] = word.rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = self.state;
        for (i, word) in words.into_iter().enumerate() {
            let (mixed, constant) = match i {
                0..20 => (b & c | !b & d, 0x5A82_7999),
                20..40 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..60 => (b & c | b & d | c & d, 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let next = a
                .rotate_left(5)
                .wrapping_add(mixed)
                .wrapping_add(e)
                .wrapping_add(constant)
                .wrapping_add(word);
            (a, b, c, d, e) = (next, a, b.rotate_left(30), c, d);
        }
        for (state, new) in self.state.iter_mut().zip([a, b, c, d, e]) {
            *state = state.wrapping_add(new);
        }
    }

    pub fn finish(mut self) -> [u8; SIZE] {
        let bits = self.length * 8;
        self.add(&[0x80]);
        while self.length % BLOCK as u64 != BLOCK as u64 - 8 {
            self.add(&[0]);
        }
        self.add(&bits.to_be_bytes());
        let mut result = [0; SIZE];
        for (bytes, state) in result.as_chunks_mut().0.iter_mut().zip(self.state) {
            *bytes = state.to_be_bytes();
        }
        result
    }
}

/// Makes codes for messages, with the method HMAC.
#[derive(Clone)]
pub struct Signer {
    inner: Sha1,
    outer: Sha1,
}

impl Signer {
    pub fn new(key: &[u8]) -> Self {
        let mut block = [0; BLOCK];
        if key.len() > BLOCK {
            let mut short = Sha1::new();
            short.add(key);
            block[..SIZE].copy_from_slice(&short.finish());
        } else {
            block[..key.len()].copy_from_slice(key);
        }
        let start = |mask: u8| {
            let mut sum = Sha1::new();
            sum.add(&block.map(|byte| byte ^ mask));
            sum
        };
        Self {
            inner: start(0x36),
            outer: start(0x5C),
        }
    }

    pub fn sign(&self, parts: &[&[u8]]) -> [u8; SIZE] {
        let mut inner = self.inner.clone();
        for part in parts {
            inner.add(part);
        }
        let mut outer = self.outer.clone();
        outer.add(&inner.finish());
        outer.finish()
    }
}

/// Makes a key from a password, with the method PBKDF2. It takes many rounds, so
/// that trying all passwords takes too long.
pub fn key_from_password(password: &[u8], salt: &[u8]) -> [u8; 32] {
    const ROUNDS: u32 = 4096;

    let signer = Signer::new(password);
    let mut key = [0; 32];
    for (number, part) in (1u32..).zip(key.chunks_mut(SIZE)) {
        let mut last = signer.sign(&[salt, &number.to_be_bytes()]);
        let mut sum = last;
        for _ in 1..ROUNDS {
            last = signer.sign(&[&last]);
            for (sum, last) in sum.iter_mut().zip(last) {
                *sum ^= last;
            }
        }
        part.copy_from_slice(&sum[..part.len()]);
    }
    key
}

pub fn self_test() {
    let mut sum = Sha1::new();
    sum.add(b"abc");
    let expected = 0xA999_3E36_4706_816A_BA3E_2571_7850_C26Cu128.to_be_bytes();
    assert_eq!(sum.finish()[..16], expected);

    // Examples from the standards for Wi-Fi and HMAC.
    let signed = Signer::new(&[0x0B; 20]).sign(&[b"Hi ", b"There"]);
    let expected = 0xB617_3186_5505_7264_E28B_C0B6_FB37_8C8Eu128.to_be_bytes();
    assert_eq!(signed[..16], expected);
    let key = key_from_password(b"password", b"IEEE");
    let expected = [
        0xF42C_6FC5_2DF0_EBEF_9EBB_4B90_B38A_5F90u128.to_be_bytes(),
        0x2E83_FE1B_135A_70E2_3AED_762E_9710_A12Eu128.to_be_bytes(),
    ];
    assert_eq!(key, expected.as_flattened());
}

//! The checksums SHA-256, SHA-384 and SHA-512, and the keys that TLS makes out
//! of them.

/// The first bits after the point of the roots of the first 80 prime numbers.
/// SHA-256 uses the upper half of the first 64.
const PARTS: [u64; 80] = roots(3);

/// The same for square roots, where SHA-384 uses the second eight.
const STARTS: [u64; 80] = roots(2);

/// 64 bits after the point of the square or cube roots of prime numbers.
const fn roots(degree: u32) -> [u64; 80] {
    let mut roots = [0; 80];
    let mut prime: u64 = 2;
    let mut count = 0;
    while count < roots.len() {
        let mut divisor = 2;
        while divisor * divisor <= prime && !prime.is_multiple_of(divisor) {
            divisor += 1;
        }
        if divisor * divisor > prime {
            roots[count] = root(prime, degree);
            count += 1;
        }
        prime += 1;
    }
    roots
}

/// Finds one bit after the other, from the highest.
const fn root(number: u64, degree: u32) -> u64 {
    // The whole part is below 32.
    let mut root: u128 = 0;
    let mut bit = 1u128 << 68;
    while bit > 0 {
        if !is_power_above(root | bit, degree, number) {
            root |= bit;
        }
        bit >>= 1;
    }
    root as u64
}

/// Is `root`, which has 64 bits after the point, too large?
const fn is_power_above(root: u128, degree: u32, number: u64) -> bool {
    let factor = [
        root as u32 as u64,
        (root >> 32) as u32 as u64,
        (root >> 64) as u64,
    ];
    // Digits of 32 bits, from the lowest.
    let mut power = [0u64; 10];
    power[0] = 1;
    let mut step = 0;
    while step < degree {
        let mut next = [0u64; 10];
        let mut i = 0;
        while i < 7 {
            let mut carry = 0;
            let mut j = 0;
            while j < 3 {
                let sum = next[i + j] + power[i] * factor[j] + carry;
                next[i + j] = sum as u32 as u64;
                carry = sum >> 32;
                j += 1;
            }
            next[i + 3] += carry;
            i += 1;
        }
        power = next;
        step += 1;
    }
    let point = 2 * degree as usize;
    let whole = power[point] | power[point + 1] << 32;
    // The root of a prime number never ends, so it is never exactly right.
    whole >= number
}

pub const MAX_SIZE: usize = 64;

/// A checksum, or a code or key made out of one.
#[derive(Clone, Copy)]
pub struct Digest {
    bytes: [u8; MAX_SIZE],
    size: usize,
}

impl Digest {
    pub fn new(bytes: &[u8]) -> Self {
        let mut digest = Self {
            bytes: [0; MAX_SIZE],
            size: bytes.len(),
        };
        digest.bytes[..bytes.len()].copy_from_slice(bytes);
        digest
    }
}

impl core::ops::Deref for Digest {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes[..self.size]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sha256,
    Sha384,
    Sha512,
}

impl Kind {
    pub fn size(self) -> usize {
        match self {
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Sha512 => 64,
        }
    }

    fn block_size(self) -> usize {
        if self == Self::Sha256 { 64 } else { 128 }
    }

    pub fn of(self, parts: &[&[u8]]) -> Digest {
        let mut hasher = Hasher::new(self);
        for part in parts {
            hasher.add(part);
        }
        hasher.finish()
    }
}

/// Reads data bit by bit. A copy of it can finish early.
#[derive(Clone)]
pub struct Hasher {
    kind: Kind,
    state: [u64; 8],
    block: [u8; 128],
    /// How many bytes came until now.
    count: u64,
}

impl Hasher {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            state: core::array::from_fn(|i| match kind {
                Kind::Sha256 => STARTS[i] >> 32,
                Kind::Sha384 => STARTS[i + 8],
                Kind::Sha512 => STARTS[i],
            }),
            block: [0; 128],
            count: 0,
        }
    }

    pub fn add(&mut self, mut data: &[u8]) {
        let size = self.kind.block_size();
        while !data.is_empty() {
            let start = (self.count % size as u64) as usize;
            let (part, rest) = data.split_at(data.len().min(size - start));
            self.block[start..start + part.len()].copy_from_slice(part);
            self.count += part.len() as u64;
            data = rest;
            if start + part.len() == size {
                self.mix();
            }
        }
    }

    pub fn finish(mut self) -> Digest {
        let size = self.kind.block_size();
        let bits = self.count * 8;
        self.add(&[0x80]);
        // The length is in the last eighth of a block, and never needs more than
        // eight bytes of it.
        let used = (self.count % size as u64) as usize;
        let is_full = used > size - size / 8;
        let end = if is_full { 2 * size } else { size } - 8;
        self.add(&[0; 256][used..end]);
        self.add(&bits.to_be_bytes());
        let mut digest = Digest {
            bytes: [0; MAX_SIZE],
            size: self.kind.size(),
        };
        if self.kind == Kind::Sha256 {
            for (bytes, word) in digest
                .bytes
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(self.state)
            {
                *bytes = (word as u32).to_be_bytes();
            }
        } else {
            for (bytes, word) in digest
                .bytes
                .as_chunks_mut::<8>()
                .0
                .iter_mut()
                .zip(self.state)
            {
                *bytes = word.to_be_bytes();
            }
            digest.bytes[digest.size..].fill(0);
        }
        digest
    }

    fn mix(&mut self) {
        if self.kind == Kind::Sha256 {
            self.mix_256();
        } else {
            self.mix_512();
        }
    }

    fn mix_256(&mut self) {
        let mut words = [0u32; 64];
        for (word, bytes) in words.iter_mut().zip(self.block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for i in 16..64 {
            let (a, b) = (words[i - 15], words[i - 2]);
            let a = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let b = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            words[i] = a
                .wrapping_add(b)
                .wrapping_add(words[i - 16])
                .wrapping_add(words[i - 7]);
        }
        let mut now = self.state.map(|word| word as u32);
        for (word, part) in words.iter().zip(PARTS) {
            let [a, b, c, d, e, f, g, h] = now;
            let first = (e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25))
                .wrapping_add((e & f) ^ (!e & g))
                .wrapping_add(h)
                .wrapping_add((part >> 32) as u32)
                .wrapping_add(*word);
            let second = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22))
                .wrapping_add((a & b) ^ (a & c) ^ (b & c));
            now = [
                first.wrapping_add(second),
                a,
                b,
                c,
                d.wrapping_add(first),
                e,
                f,
                g,
            ];
        }
        for (state, word) in self.state.iter_mut().zip(now) {
            *state = u64::from((*state as u32).wrapping_add(word));
        }
    }

    fn mix_512(&mut self) {
        let mut words = [0u64; 80];
        for (word, bytes) in words.iter_mut().zip(self.block.as_chunks::<8>().0) {
            *word = u64::from_be_bytes(*bytes);
        }
        for i in 16..80 {
            let (a, b) = (words[i - 15], words[i - 2]);
            let a = a.rotate_right(1) ^ a.rotate_right(8) ^ (a >> 7);
            let b = b.rotate_right(19) ^ b.rotate_right(61) ^ (b >> 6);
            words[i] = a
                .wrapping_add(b)
                .wrapping_add(words[i - 16])
                .wrapping_add(words[i - 7]);
        }
        let mut now = self.state;
        for (word, part) in words.iter().zip(PARTS) {
            let [a, b, c, d, e, f, g, h] = now;
            let first = (e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41))
                .wrapping_add((e & f) ^ (!e & g))
                .wrapping_add(h)
                .wrapping_add(part)
                .wrapping_add(*word);
            let second = (a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39))
                .wrapping_add((a & b) ^ (a & c) ^ (b & c));
            now = [
                first.wrapping_add(second),
                a,
                b,
                c,
                d.wrapping_add(first),
                e,
                f,
                g,
            ];
        }
        for (state, word) in self.state.iter_mut().zip(now) {
            *state = state.wrapping_add(word);
        }
    }
}

/// A key for `sign`, which is faster for many codes with the same one.
pub struct Key {
    inner: Hasher,
    outer: Hasher,
}

impl Key {
    pub fn new(key: &[u8]) -> Self {
        let mut block = [0; 64];
        if key.len() > block.len() {
            block[..32].copy_from_slice(&Kind::Sha256.of(&[key]));
        } else {
            block[..key.len()].copy_from_slice(key);
        }
        let start = |number: u8| {
            let mut hasher = Hasher::new(Kind::Sha256);
            hasher.add(&block.map(|byte| byte ^ number));
            hasher
        };
        Self {
            inner: start(0x36),
            outer: start(0x5C),
        }
    }

    pub fn sign(&self, parts: &[&[u8]]) -> Digest {
        let [mut inner, mut outer] = [self.inner.clone(), self.outer.clone()];
        for part in parts {
            inner.add(part);
        }
        outer.add(&inner.finish());
        outer.finish()
    }
}

/// A code for `parts` that only someone with the key can make. This is HMAC with
/// SHA-256.
pub fn sign(key: &[u8], parts: &[&[u8]]) -> Digest {
    Key::new(key).sign(parts)
}

/// Makes a key for one purpose out of another key. TLS calls this
/// `HKDF-Expand-Label`. At most 32 bytes.
pub fn derive(key: &[u8], purpose: &str, context: &[u8], result: &mut [u8]) {
    let length = (result.len() as u16).to_be_bytes();
    let purpose_length = [6 + purpose.len() as u8];
    let context_length = [context.len() as u8];
    let digest = sign(
        key,
        &[
            &length,
            &purpose_length,
            b"tls13 ",
            purpose.as_bytes(),
            &context_length,
            context,
            &[1],
        ],
    );
    result.copy_from_slice(&digest[..result.len()]);
}

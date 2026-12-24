//! The start of an encrypted connection between two devices that know each other's
//! key, with the Noise protocol. WireGuard uses it, and the control server as well.

use alloc::vec::Vec;
use uno::tls::blake::{self, derive};
use uno::tls::cipher::{CODE_SIZE, Cipher};
use uno::tls::exchange::{BASE, exchange};

pub type Key = [u8; 32];

/// A secret key, and the one that others may know.
#[derive(Clone)]
pub struct Pair {
    pub secret: Key,
    pub public: Key,
}

impl Pair {
    pub fn new() -> Self {
        let mut secret = [0; 32];
        uno::fill_with_random(&mut secret);
        Self::from_secret(secret)
    }

    pub fn from_secret(secret: Key) -> Self {
        Self {
            secret,
            public: exchange(&secret, &BASE),
        }
    }
}

/// What both ends know so far. The hash is about all messages until now, and the
/// chain about all secrets.
#[derive(Clone)]
pub struct Noise {
    pub hash: Key,
    chain: Key,
}

impl Noise {
    pub fn new(name: &str, about: &[u8], other: &Key) -> Self {
        let chain = blake::hash(&[name.as_bytes()]);
        let mut noise = Self { hash: chain, chain };
        noise.add(about);
        noise.add(other);
        noise
    }

    pub fn add(&mut self, data: &[u8]) {
        self.hash = blake::hash(&[&self.hash, data]);
    }

    /// Mixes in something that needs no key to be read.
    pub fn mix(&mut self, secret: &[u8]) {
        [self.chain] = derive(&self.chain, secret);
    }

    /// Mixes in what a secret key and the public one of the other end have in common,
    /// and returns a key for one message. Fails if the other key makes no sense.
    #[must_use]
    pub fn mix_keys(&mut self, own_secret: &Key, other: &Key) -> Option<Cipher> {
        let shared = exchange(own_secret, other);
        let key;
        [self.chain, key] = derive(&self.chain, &shared);
        (shared != [0; 32]).then(|| Cipher::cha_cha(&key))
    }

    /// Mixes in a secret that both have agreed on before. Ours is always empty.
    pub fn mix_shared(&mut self) -> Cipher {
        let (part, key);
        [self.chain, part, key] = derive(&self.chain, &[0; 32]);
        self.add(&part);
        Cipher::cha_cha(&key)
    }

    /// Encrypts something, with the code after it.
    pub fn seal(&mut self, cipher: &Cipher, data: &[u8]) -> Vec<u8> {
        let mut sealed = data.to_vec();
        let code = cipher.seal(&[0; 12], &self.hash, &mut sealed);
        sealed.extend_from_slice(&code);
        self.add(&sealed);
        sealed
    }

    pub fn open(&mut self, cipher: &Cipher, sealed: &[u8]) -> Option<Vec<u8>> {
        let (data, code) = sealed.split_at_checked(sealed.len().checked_sub(CODE_SIZE)?)?;
        let mut data = data.to_vec();
        let is_right = cipher.open(&[0; 12], &self.hash, &mut data, code);
        self.add(sealed);
        is_right.then_some(data)
    }

    /// The keys for everything after the start. The first one is for what the end
    /// sends that has begun.
    pub fn finish(&self) -> [Cipher; 2] {
        let keys: [Key; 2] = derive(&self.chain, &[]);
        keys.map(|key| Cipher::cha_cha(&key))
    }
}

/// Reads a key that is written with 64 digits, after something like `nodekey:`.
pub fn parse_key(text: &str, name: &str) -> Option<Key> {
    let digits = text.strip_prefix(name)?.as_bytes();
    let (pairs, rest) = digits.as_chunks::<2>();
    let mut key = [0; 32];
    if pairs.len() != key.len() || !rest.is_empty() {
        return None;
    }
    for (byte, pair) in key.iter_mut().zip(pairs) {
        let [high, low] = pair.map(|digit| char::from(digit).to_digit(16));
        *byte = (high? * 16 + low?) as u8;
    }
    // Nobody has this one, and it stands for none.
    (key != [0; 32]).then_some(key)
}

/// Shows a key like that.
pub struct Digits<'a>(pub &'a [u8]);

impl core::fmt::Display for Digits<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

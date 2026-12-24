//! The encryption AES with keys of 16 bytes, and what WPA2 does with it: packets
//! that nobody else can read or change, and keys that are inside of messages.

pub type Block = [u8; 16];
pub type Key = [u8; 16];

const ROUNDS: usize = 10;

/// Multiplies by two, in the numbers that AES uses.
const fn double(byte: u8) -> u8 {
    (byte << 1) ^ ((byte >> 7) * 0x1B)
}

const fn multiply(mut a: u8, mut b: u8) -> u8 {
    let mut result = 0;
    while b > 0 {
        if b & 1 != 0 {
            result ^= a;
        }
        a = double(a);
        b >>= 1;
    }
    result
}

/// What each byte turns into.
const FORWARD: [u8; 256] = {
    let mut table = [0; 256];
    // Three can reach every number but zero by multiplying it with itself, and
    // dividing by it in step gives the opposite of each.
    let (mut number, mut opposite) = (1u8, 1u8);
    loop {
        number ^= double(number);
        opposite = multiply(opposite, 0xF6);
        let mixed = opposite
            ^ opposite.rotate_left(1)
            ^ opposite.rotate_left(2)
            ^ opposite.rotate_left(3)
            ^ opposite.rotate_left(4);
        table[number as usize] = mixed ^ 0x63;
        if number == 1 {
            break;
        }
    }
    table[0] = 0x63;
    table
};

const BACKWARD: [u8; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        table[FORWARD[i] as usize] = i as u8;
        i += 1;
    }
    table
};

#[derive(Clone)]
pub struct Cipher([Block; ROUNDS + 1]);

impl Cipher {
    pub fn new(key: &Key) -> Self {
        let mut keys = [*key; ROUNDS + 1];
        let mut constant = 1;
        for round in 1..=ROUNDS {
            let last = keys[round - 1];
            let [a, b, c, d] = [last[12], last[13], last[14], last[15]];
            let mut word = [b, c, d, a].map(|byte| FORWARD[usize::from(byte)]);
            word[0] ^= constant;
            constant = double(constant);
            for (i, byte) in keys[round].iter_mut().enumerate() {
                word[i % 4] ^= last[i];
                *byte = word[i % 4];
            }
        }
        Self(keys)
    }

    pub fn encrypt(&self, block: &mut Block) {
        add(block, &self.0[0]);
        for (round, key) in self.0.iter().enumerate().skip(1) {
            let old = block.map(|byte| FORWARD[usize::from(byte)]);
            for (i, byte) in block.iter_mut().enumerate() {
                // Each row moves by another number of columns.
                *byte = old[(i + i % 4 * 4) % 16];
            }
            if round < ROUNDS {
                mix(block, [2, 3, 1, 1]);
            }
            add(block, key);
        }
    }

    pub fn decrypt(&self, block: &mut Block) {
        for (round, key) in self.0.iter().enumerate().skip(1).rev() {
            add(block, key);
            if round < ROUNDS {
                mix(block, [14, 11, 13, 9]);
            }
            let old = *block;
            for (i, byte) in old.into_iter().enumerate() {
                block[(i + i % 4 * 4) % 16] = BACKWARD[usize::from(byte)];
            }
        }
        add(block, &self.0[0]);
    }

    /// Encrypts or decrypts data, and returns the code that proves that nobody
    /// changed it. This is the method CCM, with codes of 8 bytes. `header` is not
    /// secret, but part of the code. The other end needs the same `number`, which
    /// must never be used twice with one key.
    fn work_on(&self, number: &[u8; 13], header: &[u8], data: &mut [u8], encrypt: bool) -> [u8; 8] {
        const WITH_HEADER_AND_8_BYTES: u8 = 0x59;

        let start = |flags: u8, count: u16| {
            let mut block = [0; 16];
            block[0] = flags;
            block[1..14].copy_from_slice(number);
            block[14..].copy_from_slice(&count.to_be_bytes());
            block
        };
        let mut code = start(WITH_HEADER_AND_8_BYTES, data.len() as u16);
        self.encrypt(&mut code);
        let [high, low] = (header.len() as u16).to_be_bytes();
        code[0] ^= high;
        code[1] ^= low;
        for (i, &byte) in header.iter().enumerate() {
            let place = (i + 2) % 16;
            if place == 0 {
                self.encrypt(&mut code);
            }
            code[place] ^= byte;
        }
        self.encrypt(&mut code);

        for (count, part) in (1u16..).zip(data.chunks_mut(16)) {
            let mut mask = start(1, count);
            self.encrypt(&mut mask);
            for ((byte, mask), code) in part.iter_mut().zip(mask).zip(&mut code) {
                let changed = *byte ^ mask;
                *code ^= if encrypt { *byte } else { changed };
                *byte = changed;
            }
            self.encrypt(&mut code);
        }
        let mut mask = start(1, 0);
        self.encrypt(&mut mask);
        core::array::from_fn(|i| code[i] ^ mask[i])
    }

    pub fn seal(&self, number: &[u8; 13], header: &[u8], data: &mut [u8]) -> [u8; 8] {
        self.work_on(number, header, data, true)
    }

    /// Returns false if someone changed the data, or used another key.
    pub fn open(&self, number: &[u8; 13], header: &[u8], data: &mut [u8], code: &[u8]) -> bool {
        is_same(&self.work_on(number, header, data, false), code)
    }

    /// Reads a key that is inside of a message, with the method from RFC 3394.
    /// The data has 8 bytes more than the key, which is at the start afterwards.
    pub fn unwrap<'a>(&self, data: &'a mut [u8]) -> Option<&'a [u8]> {
        let (parts, rest) = data.as_chunks_mut::<8>();
        if parts.len() < 3 || !rest.is_empty() {
            return None;
        }
        let count = parts.len() - 1;
        let mut first = parts[0];
        for step in (1..=6 * count as u64).rev() {
            let place = (step as usize - 1) % count + 1;
            let mut block = [0; 16];
            block[..8].copy_from_slice(&(u64::from_be_bytes(first) ^ step).to_be_bytes());
            block[8..].copy_from_slice(&parts[place]);
            self.decrypt(&mut block);
            first.copy_from_slice(&block[..8]);
            parts[place].copy_from_slice(&block[8..]);
        }
        (first == [0xA6; 8]).then_some(&data[8..])
    }

    /// The opposite of `unwrap`. The first 8 bytes are for the result.
    #[cfg(feature = "self-test")]
    pub fn wrap(&self, data: &mut [u8]) {
        let (parts, _) = data.as_chunks_mut::<8>();
        let count = parts.len() - 1;
        parts[0] = [0xA6; 8];
        for step in 1..=6 * count as u64 {
            let place = (step as usize - 1) % count + 1;
            let mut block = [0; 16];
            block[..8].copy_from_slice(&parts[0]);
            block[8..].copy_from_slice(&parts[place]);
            self.encrypt(&mut block);
            let first = u64::from_be_bytes(*block.first_chunk().expect("it is longer"));
            parts[0] = (first ^ step).to_be_bytes();
            parts[place].copy_from_slice(&block[8..]);
        }
    }
}

fn add(block: &mut Block, key: &Block) {
    for (byte, key) in block.iter_mut().zip(key) {
        *byte ^= key;
    }
}

/// Mixes the bytes of each column.
fn mix(block: &mut Block, factors: [u8; 4]) {
    for column in block.as_chunks_mut::<4>().0 {
        let old = *column;
        for (i, byte) in column.iter_mut().enumerate() {
            *byte = (0..4).fold(0, |sum, j| sum ^ multiply(old[j], factors[(j + 4 - i) % 4]));
        }
    }
}

/// Compares codes. This always takes the same time, which could otherwise tell
/// someone how much of a guess was right.
pub fn is_same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |sum, (a, b)| sum | a ^ b) == 0
}

pub fn self_test() {
    // Examples from the standards for AES, and RFC 3394.
    let cipher = Cipher::new(&core::array::from_fn(|i| i as u8));
    let text: Block = core::array::from_fn(|i| i as u8 * 0x11);
    let mut block = text;
    cipher.encrypt(&mut block);
    let expected = 0x69C4_E0D8_6A7B_0430_D8CD_B780_70B4_C55Au128;
    assert_eq!(u128::from_be_bytes(block), expected);
    cipher.decrypt(&mut block);
    assert_eq!(block, text);

    let mut data = [0; 24];
    data[..8].copy_from_slice(&0x1FA6_8B0A_8112_B447u64.to_be_bytes());
    data[8..16].copy_from_slice(&0xAEF3_4BD8_FB5A_7B82u64.to_be_bytes());
    data[16..].copy_from_slice(&0x9D3E_8623_71D2_CFE5u64.to_be_bytes());
    let mut damaged = data;
    damaged[5] ^= 1;
    assert_eq!(cipher.unwrap(&mut data), Some(&text[..]));
    assert_eq!(cipher.unwrap(&mut damaged), None);
}

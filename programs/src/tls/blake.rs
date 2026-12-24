//! BLAKE2s, a fast hash that also works with a key, and what tunnels make from it.

pub const SIZE: usize = 32;
const BLOCK: usize = 64;

const START: [u32; 8] = [
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
];

/// In which order each round uses the words of a block.
const ORDER: [[u8; 16]; 10] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
];

struct Hasher {
    state: [u32; 8],
    block: [u8; BLOCK],
    /// How much of the block is in use.
    used: usize,
    count: u64,
}

impl Hasher {
    fn new(key: &[u8], size: usize) -> Self {
        let mut state = START;
        state[0] ^= 0x0101_0000 | (key.len() as u32) << 8 | size as u32;
        let mut hasher = Self {
            state,
            block: [0; BLOCK],
            used: 0,
            count: 0,
        };
        if !key.is_empty() {
            hasher.block[..key.len()].copy_from_slice(key);
            hasher.used = BLOCK;
        }
        hasher
    }

    fn add(&mut self, mut data: &[u8]) {
        while !data.is_empty() {
            // The last block is different, so a full one waits for more data.
            if self.used == BLOCK {
                self.mix(false);
                self.used = 0;
            }
            let count = data.len().min(BLOCK - self.used);
            self.block[self.used..][..count].copy_from_slice(&data[..count]);
            self.used += count;
            data = &data[count..];
        }
    }

    fn finish(mut self) -> [u8; SIZE] {
        self.block[self.used..].fill(0);
        self.mix(true);
        let mut result = [0; SIZE];
        result.copy_from_slice(self.state.map(u32::to_le_bytes).as_flattened());
        result
    }

    fn mix(&mut self, is_last: bool) {
        self.count += self.used as u64;
        let words: [u32; 16] =
            core::array::from_fn(|i| u32::from_le_bytes(self.block.as_chunks().0[i]));
        let mut now = [0; 16];
        now[..8].copy_from_slice(&self.state);
        now[8..].copy_from_slice(&START);
        now[12] ^= self.count as u32;
        now[13] ^= (self.count >> 32) as u32;
        if is_last {
            now[14] = !now[14];
        }
        for order in &ORDER {
            let mut quarter = |place: usize, a: usize, b: usize, c: usize, d: usize| {
                for (offset, right_d, right_b) in [(0, 16, 12), (1, 8, 7)] {
                    let word = words[usize::from(order[place * 2 + offset])];
                    now[a] = now[a].wrapping_add(now[b]).wrapping_add(word);
                    now[d] = (now[d] ^ now[a]).rotate_right(right_d);
                    now[c] = now[c].wrapping_add(now[d]);
                    now[b] = (now[b] ^ now[c]).rotate_right(right_b);
                }
            };
            for i in 0..4 {
                quarter(i, i, i + 4, i + 8, i + 12);
            }
            for i in 0..4 {
                quarter(i + 4, i, 4 + (i + 1) % 4, 8 + (i + 2) % 4, 12 + (i + 3) % 4);
            }
        }
        for (i, word) in self.state.iter_mut().enumerate() {
            *word ^= now[i] ^ now[i + 8];
        }
    }
}

/// The hash of some parts, one after the other.
pub fn hash(parts: &[&[u8]]) -> [u8; SIZE] {
    let mut hasher = Hasher::new(&[], SIZE);
    parts.iter().for_each(|part| hasher.add(part));
    hasher.finish()
}

/// A short code that only someone with the key can make. The key has at most 32 bytes.
pub fn code(key: &[u8], data: &[u8]) -> [u8; 16] {
    let mut hasher = Hasher::new(key, 16);
    hasher.add(data);
    *hasher.finish().first_chunk().expect("it is longer")
}

/// HMAC, another way to use a hash with a key. The key has at most 64 bytes.
fn sign(key: &[u8], parts: &[&[u8]]) -> [u8; SIZE] {
    let mut block = [0x36; BLOCK];
    for (byte, key) in block.iter_mut().zip(key) {
        *byte ^= key;
    }
    let mut inner = Hasher::new(&[], SIZE);
    inner.add(&block);
    parts.iter().for_each(|part| inner.add(part));
    let inner = inner.finish();
    let outer = block.map(|byte| byte ^ 0x36 ^ 0x5C);
    hash(&[&outer, &inner])
}

/// Makes several secrets out of one that others may know a little about.
pub fn derive<const N: usize>(key: &[u8; SIZE], secret: &[u8]) -> [[u8; SIZE]; N] {
    let first = sign(key, &[secret]);
    let mut result = [[0; SIZE]; N];
    for i in 0..N {
        let before: &[u8] = if i == 0 { &[] } else { &result[i - 1] };
        result[i] = sign(&first, &[before, &[i as u8 + 1]]);
    }
    result
}

pub(super) fn self_test() {
    // RFC 7693, and what other programs make of the same data.
    let start = |hash: [u8; SIZE]| u64::from_be_bytes(*hash.first_chunk().unwrap());
    assert_eq!(start(hash(&[b"a", b"bc"])), 0x508C_5E8C_327C_14E2);
    let data: [u8; 200] = core::array::from_fn(|i| i as u8);
    assert_eq!(start(hash(&[&data])), 0x6D24_4E1A_06CE_4EF5);
    let key: [u8; 32] = core::array::from_fn(|i| i as u8);
    assert_eq!(
        u128::from_be_bytes(code(&key, &data[..64])),
        0xF1EF_A90D_2547_0368_41EC_D362_7FAF_BC36
    );
    let [one, two, three] = derive(&key, b"secret");
    assert_eq!(
        [one, two, three].map(start),
        [
            0xCF9F_1932_7D9A_2AE0,
            0x795E_795F_53E9_3D25,
            0x1EF4_CE00_FCD2_934D
        ]
    );
}

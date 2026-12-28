//! Unpacks files in archives, as in RFC 1951.

use super::Result;
use alloc::vec;
use alloc::vec::Vec;

const DAMAGED: &str = "a file in the app is damaged";
/// The longest codes have this many bits.
const LONGEST: usize = 15;
/// Codes up to this many bits take one look at a table.
const QUICK: usize = 10;

struct Bits<'a> {
    data: &'a [u8],
    held: u64,
    count: u32,
    /// Bits at the end that are not really there.
    missing: u32,
}

impl Bits<'_> {
    fn fill(&mut self) {
        while self.count <= 56 {
            let byte = match self.data.split_first() {
                Some((&byte, rest)) => {
                    self.data = rest;
                    byte
                }
                None => {
                    self.missing += 8;
                    0
                }
            };
            self.held |= u64::from(byte) << self.count;
            self.count += 8;
        }
    }

    fn skip(&mut self, count: u32) {
        self.held >>= count;
        self.count -= count;
    }

    fn take(&mut self, count: u32) -> usize {
        if self.count < count {
            self.fill();
        }
        let value = self.held & ((1 << count) - 1);
        self.skip(count);
        value as usize
    }

    fn is_over(&self) -> bool {
        self.missing > self.count
    }
}

struct Codes {
    /// For the next bits: the symbol times 16, plus the length of its code.
    quick: Vec<u16>,
    /// How many codes there are of each length.
    counts: [u16; LONGEST + 1],
    /// The symbols in the order of their codes.
    symbols: Vec<u16>,
}

impl Codes {
    fn new(lengths: &[u8]) -> Result<Self> {
        let mut counts = [0_u16; LONGEST + 1];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        counts[0] = 0;
        let (mut places, mut firsts) = ([0_usize; LONGEST + 2], [0_u32; LONGEST + 2]);
        for length in 1..=LONGEST {
            let count = counts[length];
            places[length + 1] = places[length] + usize::from(count);
            firsts[length + 1] = (firsts[length] + u32::from(count)) << 1;
            if firsts[length] + u32::from(count) > 1 << length {
                return Err(DAMAGED);
            }
        }
        let mut symbols = vec![0; lengths.len()];
        let mut quick = vec![0; 1 << QUICK];
        for (symbol, &length) in lengths.iter().enumerate() {
            let length = usize::from(length);
            if length == 0 {
                continue;
            }
            symbols[places[length]] = symbol as u16;
            places[length] += 1;
            let code = firsts[length];
            firsts[length] += 1;
            if length <= QUICK {
                let turned = (code.reverse_bits() >> (32 - length)) as usize;
                let entry = (symbol << 4 | length) as u16;
                let all = quick.iter_mut().skip(turned).step_by(1 << length);
                all.for_each(|to| *to = entry);
            }
        }
        Ok(Self {
            quick,
            counts,
            symbols,
        })
    }

    fn next(&self, bits: &mut Bits) -> Result<usize> {
        if bits.count < LONGEST as u32 {
            bits.fill();
        }
        let entry = self.quick[bits.held as usize & ((1 << QUICK) - 1)];
        if entry != 0 {
            bits.skip(u32::from(entry & 15));
            return Ok(usize::from(entry >> 4));
        }
        let (mut code, mut first, mut place) = (0, 0, 0);
        for length in 1..=LONGEST {
            code |= (bits.held >> (length - 1)) as usize & 1;
            let count = usize::from(self.counts[length]);
            if code < first + count {
                bits.skip(length as u32);
                return Ok(self.symbols[place + code - first].into());
            }
            place += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(DAMAGED)
    }
}

const LENGTHS: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_BITS: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCES: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];

/// Reads the codes that a block brings with it.
fn own_codes(bits: &mut Bits) -> Result<(Codes, Codes)> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let (count, far, own) = (bits.take(5) + 257, bits.take(5) + 1, bits.take(4) + 4);
    let mut lengths = [0; 19];
    for &place in &ORDER[..own] {
        lengths[place] = bits.take(3) as u8;
    }
    let codes = Codes::new(&lengths)?;
    let mut lengths = Vec::with_capacity(count + far);
    while lengths.len() < count + far {
        let (value, times) = match codes.next(bits)? {
            16 => (*lengths.last().ok_or(DAMAGED)?, 3 + bits.take(2)),
            17 => (0, 3 + bits.take(3)),
            18 => (0, 11 + bits.take(7)),
            length => (length as u8, 1),
        };
        lengths.resize(lengths.len() + times, value);
    }
    if lengths.len() > count + far || bits.is_over() {
        return Err(DAMAGED);
    }
    Ok((
        Codes::new(&lengths[..count])?,
        Codes::new(&lengths[count..])?,
    ))
}

fn usual_codes() -> Result<(Codes, Codes)> {
    let mut lengths = [8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Ok((Codes::new(&lengths)?, Codes::new(&[5; 30])?))
}

/// Unpacks data that has to have exactly this size in the end.
pub fn unpack(data: &[u8], size: usize) -> Result<Vec<u8>> {
    let mut bits = Bits {
        data,
        held: 0,
        count: 0,
        missing: 0,
    };
    let mut result: Vec<u8> = Vec::new();
    result
        .try_reserve_exact(size)
        .map_err(|_| "there is not enough memory")?;
    loop {
        let is_last = bits.take(1) == 1;
        let (codes, far) = match bits.take(2) {
            0 => {
                let rest = bits.count % 8;
                bits.skip(rest);
                let length = bits.take(16);
                if length ^ 0xFFFF != bits.take(16) || result.len() + length > size {
                    return Err(DAMAGED);
                }
                for _ in 0..length {
                    result.push(bits.take(8) as u8);
                }
                if bits.is_over() {
                    return Err(DAMAGED);
                }
                if is_last {
                    break;
                }
                continue;
            }
            1 => usual_codes()?,
            2 => own_codes(&mut bits)?,
            _ => return Err(DAMAGED),
        };
        loop {
            let symbol = codes.next(&mut bits)?;
            if symbol < 256 {
                if result.len() == size {
                    return Err(DAMAGED);
                }
                result.push(symbol as u8);
                continue;
            }
            if symbol == 256 {
                break;
            }
            let more = *LENGTH_BITS.get(symbol - 257).ok_or(DAMAGED)?;
            let length = usize::from(LENGTHS[symbol - 257]) + bits.take(more.into());
            let symbol = far.next(&mut bits)?;
            let start = usize::from(*DISTANCES.get(symbol).ok_or(DAMAGED)?);
            let distance = start + bits.take((symbol as u32 / 2).saturating_sub(1));
            if distance > result.len() || result.len() + length > size || bits.is_over() {
                return Err(DAMAGED);
            }
            let from = result.len() - distance;
            if distance >= length {
                result.extend_from_within(from..from + length);
            } else {
                // It copies what it has just written.
                for place in from..from + length {
                    result.push(result[place]);
                }
            }
        }
        if bits.is_over() {
            return Err(DAMAGED);
        }
        if is_last {
            break;
        }
    }
    if result.len() == size {
        Ok(result)
    } else {
        Err(DAMAGED)
    }
}

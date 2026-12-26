//! Checksums, and numbers as bytes.

use super::text;
use crate::values::types::Entry;
use crate::values::types::bytes::bytes_of;
use crate::values::value::Value;
use alloc::format;
use alloc::vec::Vec;
use uno::tls::hash::Kind;

/// Fills up data to whole blocks, as MD5 and SHA-1 want it.
fn blocks(data: &[u8], is_big: bool) -> Vec<u8> {
    let mut all = data.to_vec();
    all.push(0x80);
    all.resize(all.len().next_multiple_of(64), 0);
    if all.len() - data.len() < 9 {
        all.resize(all.len() + 64, 0);
    }
    let bits = data.len() as u64 * 8;
    let end = all.len() - 8;
    all[end..].copy_from_slice(&if is_big {
        bits.to_be_bytes()
    } else {
        bits.to_le_bytes()
    });
    all
}

fn md5(data: &[u8]) -> Vec<u8> {
    const TURNS: [[u32; 4]; 4] = [
        [7, 12, 17, 22],
        [5, 9, 14, 20],
        [4, 11, 16, 23],
        [6, 10, 15, 21],
    ];
    let parts: [u32; 64] = core::array::from_fn(|place| {
        (crate::values::floats::sin(place as f64 + 1.0).abs() * 4_294_967_296.0) as u32
    });
    let mut state = [0x6745_2301u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476];
    for block in blocks(data, false).as_chunks::<64>().0 {
        let words: [u32; 16] =
            core::array::from_fn(|place| u32::from_le_bytes(block.as_chunks::<4>().0[place]));
        let [mut a, mut b, mut c, mut d] = state;
        for step in 0..64 {
            let (mixed, word) = match step / 16 {
                0 => ((b & c) | (!b & d), step),
                1 => ((d & b) | (!d & c), (5 * step + 1) % 16),
                2 => (b ^ c ^ d, (3 * step + 5) % 16),
                _ => (c ^ (b | !d), 7 * step % 16),
            };
            let sum = a
                .wrapping_add(mixed)
                .wrapping_add(parts[step])
                .wrapping_add(words[word]);
            let next = b.wrapping_add(sum.rotate_left(TURNS[step / 16][step % 4]));
            (a, d, c, b) = (d, c, b, next);
        }
        for (state, word) in state.iter_mut().zip([a, b, c, d]) {
            *state = state.wrapping_add(word);
        }
    }
    state.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn sha1(data: &[u8]) -> Vec<u8> {
    let mut state = [
        0x6745_2301u32,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    for block in blocks(data, true).as_chunks::<64>().0 {
        let mut words = [0u32; 80];
        for (word, bytes) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for i in 16..80 {
            words[i] = (words[i - 3] ^ words[i - 8] ^ words[i - 14] ^ words[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = state;
        for (step, word) in words.iter().enumerate() {
            let (mixed, part) = match step / 20 {
                0 => ((b & c) | (!b & d), 0x5A82_7999),
                1 => (b ^ c ^ d, 0x6ED9_EBA1),
                2 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6u32),
            };
            let next = a
                .rotate_left(5)
                .wrapping_add(mixed)
                .wrapping_add(e)
                .wrapping_add(part)
                .wrapping_add(*word);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, next);
        }
        for (state, word) in state.iter_mut().zip([a, b, c, d, e]) {
            *state = state.wrapping_add(word);
        }
    }
    state.iter().flat_map(|word| word.to_be_bytes()).collect()
}

pub const FUNCTIONS: &[Entry] = &[
    ("digest", |m, g| {
        let [kind, data] = g.fixed(m, "digest", ["kind", "data"], 2)?;
        let data = bytes_of(m, &data)?;
        let digest = match &*text(m, &kind)? {
            "md5" => md5(&data),
            "sha1" => sha1(&data),
            "sha256" => Kind::Sha256.of(&[&data]).to_vec(),
            "sha384" => Kind::Sha384.of(&[&data]).to_vec(),
            "sha512" => Kind::Sha512.of(&[&data]).to_vec(),
            other => return Err(m.value_error(format!("unsupported hash type {other}"))),
        };
        Ok(Value::bytes(digest))
    }),
    ("crc32", |m, g| {
        let [data, start] = g.fixed(m, "crc32", ["data", "value"], 1)?;
        let start = if start.is_missing() {
            0
        } else {
            m.index(&start)? as u32
        };
        let mut sum = !start;
        for &byte in bytes_of(m, &data)?.iter() {
            sum ^= u32::from(byte);
            for _ in 0..8 {
                sum = sum >> 1 ^ if sum & 1 == 1 { 0xEDB8_8320 } else { 0 };
            }
        }
        Ok(Value::Int((!sum).into()))
    }),
    ("float_bits", |m, g| {
        let [number, size] = g.fixed(m, "float_bits", ["number", "size"], 2)?;
        let number = m.float(&number)?;
        Ok(if m.index(&size)? == 4 {
            let short = number as f32;
            if short.is_infinite() && number.is_finite() {
                return Err(m.error("OverflowError", "float too large to pack with f format"));
            }
            Value::Int(short.to_bits().into())
        } else {
            crate::values::big::Big::from_parts(false, number.to_bits().into()).into()
        })
    }),
    ("float_from_bits", |m, g| {
        let [bits, size] = g.fixed(m, "float_from_bits", ["bits", "size"], 2)?;
        let bits = m.big(&bits)?.bytes(8, false).unwrap_or_default();
        let bits = bits
            .iter()
            .rev()
            .fold(0u64, |all, &byte| all << 8 | u64::from(byte));
        Ok(if m.index(&size)? == 4 {
            f64::from(f32::from_bits(bits as u32)).into()
        } else {
            f64::from_bits(bits).into()
        })
    }),
];

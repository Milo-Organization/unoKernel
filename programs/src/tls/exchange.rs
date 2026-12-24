//! X25519, with which two devices agree on a secret that nobody else learns,
//! even if someone reads everything that they send.

/// The point that everyone starts from.
pub const BASE: [u8; 32] = {
    let mut base = [0; 32];
    base[0] = 9;
    base
};

const LOW_51: u64 = (1 << 51) - 1;

/// A number below 2^255 - 19, or a little more, in five parts of 51 bits.
/// Calculating with these always takes the same time.
#[derive(Clone, Copy)]
struct Number([u64; 5]);

impl Number {
    const ZERO: Self = Self([0; 5]);
    const ONE: Self = Self([1, 0, 0, 0, 0]);

    fn from_bytes(bytes: &[u8; 32]) -> Self {
        let words: [u64; 4] = core::array::from_fn(|i| u64::from_le_bytes(bytes.as_chunks().0[i]));
        Self([
            words[0] & LOW_51,
            (words[0] >> 51 | words[1] << 13) & LOW_51,
            (words[1] >> 38 | words[2] << 26) & LOW_51,
            (words[2] >> 25 | words[3] << 39) & LOW_51,
            // The highest bit does not count.
            words[3] >> 12 & LOW_51,
        ])
    }

    fn to_bytes(self) -> [u8; 32] {
        let mut parts = self.carry().carry().0;
        // If adding 19 reaches 2^255, the number was too large.
        let over = parts.iter().fold(19, |carry, part| (part + carry) >> 51);
        let mut carry = over * 19;
        for part in &mut parts {
            *part += carry;
            carry = *part >> 51;
            *part &= LOW_51;
        }
        let [a, b, c, d, e] = parts;
        let words = [
            a | b << 51,
            b >> 13 | c << 38,
            c >> 26 | d << 25,
            d >> 39 | e << 12,
        ];
        let mut bytes = [0; 32];
        bytes.copy_from_slice(words.map(u64::to_le_bytes).as_flattened());
        bytes
    }

    fn carry(self) -> Self {
        let mut parts = self.0;
        let mut carry = 0;
        for part in &mut parts {
            *part += carry;
            carry = *part >> 51;
            *part &= LOW_51;
        }
        parts[0] += carry * 19;
        Self(parts)
    }

    fn add(self, other: Self) -> Self {
        Self(core::array::from_fn(|i| self.0[i] + other.0[i])).carry()
    }

    fn subtract(self, other: Self) -> Self {
        // Four times 2^255 - 19, so that it never gets below zero.
        const FOUR: [u64; 5] = [
            4 * (LOW_51 - 18),
            4 * LOW_51,
            4 * LOW_51,
            4 * LOW_51,
            4 * LOW_51,
        ];
        Self(core::array::from_fn(|i| self.0[i] + FOUR[i] - other.0[i])).carry()
    }

    fn multiply(self, other: Self) -> Self {
        let mut sums = [0u128; 5];
        for (i, a) in self.0.iter().enumerate() {
            for (j, b) in other.0.iter().enumerate() {
                // What is above 2^255 comes back at the bottom, 19 times.
                let factor = if i + j < 5 { 1 } else { 19 };
                sums[(i + j) % 5] += u128::from(*a) * u128::from(b * factor);
            }
        }
        let mut parts = [0; 5];
        let mut carry = 0;
        for (part, sum) in parts.iter_mut().zip(sums) {
            let sum = sum + carry;
            *part = sum as u64 & LOW_51;
            carry = sum >> 51;
        }
        parts[0] += carry as u64 * 19;
        Self(parts).carry()
    }

    /// One divided by it, which is the power of 2^255 - 21.
    fn invert(self) -> Self {
        let mut result = Self::ONE;
        for bit in (0..255).rev() {
            result = result.multiply(result);
            if bit != 2 && bit != 4 {
                result = result.multiply(self);
            }
        }
        result
    }

    /// Exchanges the two if `yes` is one, and nobody can tell from the time.
    fn swap(a: &mut Self, b: &mut Self, yes: u64) {
        let mask = 0u64.wrapping_sub(yes);
        for (a, b) in a.0.iter_mut().zip(&mut b.0) {
            let change = (*a ^ *b) & mask;
            *a ^= change;
            *b ^= change;
        }
    }
}

/// What the other side can know, if `point` is `BASE`. With the point of the
/// other side, it is the secret of both.
pub fn exchange(secret: &[u8; 32], point: &[u8; 32]) -> [u8; 32] {
    let mut secret = *secret;
    secret[0] &= 0xF8;
    secret[31] = secret[31] & 0x7F | 0x40;
    let start = Number::from_bytes(point);
    let (mut a, mut b) = ((Number::ONE, Number::ZERO), (start, Number::ONE));
    let mut is_swapped = 0;
    for bit in (0..255).rev() {
        let now = u64::from(secret[bit / 8] >> (bit % 8) & 1);
        Number::swap(&mut a.0, &mut b.0, is_swapped ^ now);
        Number::swap(&mut a.1, &mut b.1, is_swapped ^ now);
        is_swapped = now;

        let (sum, difference) = (a.0.add(a.1), a.0.subtract(a.1));
        let left = b.0.subtract(b.1).multiply(sum);
        let right = b.0.add(b.1).multiply(difference);
        let (square, other) = (sum.multiply(sum), difference.multiply(difference));
        let both = left.add(right);
        let apart = left.subtract(right);
        b = (both.multiply(both), apart.multiply(apart).multiply(start));
        let change = square.subtract(other);
        let scaled = change.multiply(Number([121_665, 0, 0, 0, 0]));
        a = (square.multiply(other), change.multiply(square.add(scaled)));
    }
    Number::swap(&mut a.0, &mut b.0, is_swapped);
    Number::swap(&mut a.1, &mut b.1, is_swapped);
    a.0.multiply(a.1.invert()).to_bytes()
}

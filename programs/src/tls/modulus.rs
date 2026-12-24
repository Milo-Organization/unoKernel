//! Calculating with large numbers, where everything is the rest after dividing by
//! the same odd number. It is only for checking signatures, which are no secret,
//! so it can take longer for some numbers than for others.

/// The lowest 64 bits come first.
pub type Number<const N: usize> = [u64; N];

pub struct Modulus<const N: usize> {
    pub value: Number<N>,
    /// Makes the lowest word zero.
    inverse: u64,
    /// 2^(64 * N) and its square. Numbers get multiplied by the first one, which
    /// makes dividing unnecessary.
    pub one: Number<N>,
    square: Number<N>,
}

impl<const N: usize> Modulus<N> {
    pub fn new(value: Number<N>) -> Option<Self> {
        if value[0] & 1 == 0 || is_less(&value, &from_small(3)) {
            return None;
        }
        // Each step makes twice as many bits right.
        let mut inverse = value[0];
        for _ in 0..5 {
            inverse = inverse.wrapping_mul(2u64.wrapping_sub(value[0].wrapping_mul(inverse)));
        }
        let mut modulus = Self {
            value,
            inverse: inverse.wrapping_neg(),
            one: [0; N],
            square: [0; N],
        };
        let mut power = from_small(1);
        for _ in 0..64 * N {
            power = modulus.add(&power, &power);
        }
        modulus.one = power;
        for _ in 0..64 * N {
            power = modulus.add(&power, &power);
        }
        modulus.square = power;
        Some(modulus)
    }

    /// Prepares a number for `multiply`. It has to be less than the modulus.
    pub fn enter(&self, number: &Number<N>) -> Number<N> {
        self.multiply(number, &self.square)
    }

    pub fn leave(&self, number: &Number<N>) -> Number<N> {
        self.multiply(number, &from_small(1))
    }

    pub fn add(&self, a: &Number<N>, b: &Number<N>) -> Number<N> {
        let (sum, carry) = add(a, b);
        if carry || !is_less(&sum, &self.value) {
            subtract(&sum, &self.value).0
        } else {
            sum
        }
    }

    pub fn subtract(&self, a: &Number<N>, b: &Number<N>) -> Number<N> {
        let (difference, is_negative) = subtract(a, b);
        if is_negative {
            add(&difference, &self.value).0
        } else {
            difference
        }
    }

    /// Multiplies, and divides by 2^(64 * N).
    pub fn multiply(&self, a: &Number<N>, b: &Number<N>) -> Number<N> {
        let mut sum = [0; N];
        let mut top = 0;
        for &word in a {
            let high = add_product(&mut sum, b, word);
            let (next, is_over) = high.overflowing_add(top);
            // The lowest word gets zero, so the rest can move down.
            let factor = sum[0].wrapping_mul(self.inverse);
            let high = add_product(&mut sum, &self.value, factor);
            sum.rotate_left(1);
            let (last, is_over_again) = next.overflowing_add(high);
            sum[N - 1] = last;
            top = u64::from(is_over) + u64::from(is_over_again);
        }
        if top > 0 || !is_less(&sum, &self.value) {
            subtract(&sum, &self.value).0
        } else {
            sum
        }
    }

    /// `number` has to be prepared, and the result is as well.
    pub fn power(&self, number: &Number<N>, exponent: &[u64]) -> Number<N> {
        let mut result = self.one;
        for bit in (0..64 * exponent.len()).rev() {
            result = self.multiply(&result, &result);
            if is_set(exponent, bit) {
                result = self.multiply(&result, number);
            }
        }
        result
    }

    /// One divided by the number. This only works if the modulus is prime.
    pub fn invert(&self, number: &Number<N>) -> Number<N> {
        self.power(number, &subtract(&self.value, &from_small(2)).0)
    }
}

pub fn is_set(number: &[u64], bit: usize) -> bool {
    number[bit / 64] >> (bit % 64) & 1 != 0
}

/// Adds `a * b` to the sum, and returns what does not fit.
fn add_product<const N: usize>(sum: &mut Number<N>, a: &Number<N>, b: u64) -> u64 {
    let mut carry = 0;
    for (sum, a) in sum.iter_mut().zip(a) {
        let part = u128::from(*a) * u128::from(b) + u128::from(*sum) + carry;
        *sum = part as u64;
        carry = part >> 64;
    }
    carry as u64
}

pub fn from_small<const N: usize>(small: u64) -> Number<N> {
    let mut number = [0; N];
    number[0] = small;
    number
}

pub fn is_zero(number: &[u64]) -> bool {
    number.iter().all(|&word| word == 0)
}

pub fn is_less<const N: usize>(a: &Number<N>, b: &Number<N>) -> bool {
    a.iter().rev().lt(b.iter().rev())
}

pub fn add<const N: usize>(a: &Number<N>, b: &Number<N>) -> (Number<N>, bool) {
    let mut is_over = false;
    let sum = core::array::from_fn(|i| {
        let (sum, first) = a[i].overflowing_add(b[i]);
        let (sum, second) = sum.overflowing_add(is_over.into());
        is_over = first || second;
        sum
    });
    (sum, is_over)
}

fn subtract<const N: usize>(a: &Number<N>, b: &Number<N>) -> (Number<N>, bool) {
    let mut is_negative = false;
    let difference = core::array::from_fn(|i| {
        let (difference, first) = a[i].overflowing_sub(b[i]);
        let (difference, second) = difference.overflowing_sub(is_negative.into());
        is_negative = first || second;
        difference
    });
    (difference, is_negative)
}

/// The highest byte comes first. Returns nothing if the number is too large.
pub fn from_bytes<const N: usize>(bytes: &[u8]) -> Option<Number<N>> {
    let mut number = [0; N];
    for (place, &byte) in bytes.iter().rev().enumerate() {
        match number.get_mut(place / 8) {
            Some(word) => *word |= u64::from(byte) << (place % 8 * 8),
            None if byte == 0 => {}
            None => return None,
        }
    }
    Some(number)
}

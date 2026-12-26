//! Whole numbers of any size.

use super::value::Value;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

/// The digits are in base 2^32, with the lowest first and no zeros at the end.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Big {
    is_negative: bool,
    digits: Vec<u32>,
}

impl From<i32> for Big {
    fn from(number: i32) -> Self {
        i64::from(number).into()
    }
}

impl From<i64> for Big {
    fn from(number: i64) -> Self {
        Self::from_parts(number < 0, number.unsigned_abs().into())
    }
}

impl From<Big> for Value {
    fn from(number: Big) -> Self {
        match number.small() {
            Some(small) => Value::Int(small),
            None => Value::Big(Rc::new(number)),
        }
    }
}

impl From<i128> for Big {
    fn from(number: i128) -> Self {
        Self::from_parts(number < 0, number.unsigned_abs())
    }
}

fn trim(digits: &mut Vec<u32>) {
    while digits.last() == Some(&0) {
        digits.pop();
    }
}

fn compare(one: &[u32], two: &[u32]) -> Ordering {
    let by_length = one.len().cmp(&two.len());
    by_length.then_with(|| one.iter().rev().cmp(two.iter().rev()))
}

fn add(one: &[u32], two: &[u32]) -> Vec<u32> {
    let (long, short) = if one.len() >= two.len() {
        (one, two)
    } else {
        (two, one)
    };
    let mut result = Vec::with_capacity(long.len() + 1);
    let mut carry = 0;
    for (place, &digit) in long.iter().enumerate() {
        let sum = u64::from(digit) + u64::from(short.get(place).copied().unwrap_or(0)) + carry;
        result.push(sum as u32);
        carry = sum >> 32;
    }
    if carry > 0 {
        result.push(carry as u32);
    }
    result
}

/// The first one has to be at least as big.
fn subtract(one: &[u32], two: &[u32]) -> Vec<u32> {
    let mut result = Vec::with_capacity(one.len());
    let mut borrow = 0;
    for (place, &digit) in one.iter().enumerate() {
        let less = u64::from(two.get(place).copied().unwrap_or(0)) + borrow;
        let digit = u64::from(digit);
        borrow = u64::from(digit < less);
        result.push((digit + (borrow << 32) - less) as u32);
    }
    trim(&mut result);
    result
}

fn multiply(one: &[u32], two: &[u32]) -> Vec<u32> {
    let mut result = vec![0u32; one.len() + two.len()];
    for (place, &digit) in one.iter().enumerate() {
        let mut carry = 0;
        for (other_place, &other) in two.iter().enumerate() {
            let at = &mut result[place + other_place];
            let sum = u64::from(digit) * u64::from(other) + u64::from(*at) + carry;
            *at = sum as u32;
            carry = sum >> 32;
        }
        result[place + two.len()] = carry as u32;
    }
    trim(&mut result);
    result
}

/// Divides by one digit, and returns what is left over.
fn divide_small(digits: &mut [u32], by: u32) -> u32 {
    let mut rest = 0;
    for digit in digits.iter_mut().rev() {
        let now = rest << 32 | u64::from(*digit);
        *digit = (now / u64::from(by)) as u32;
        rest = now % u64::from(by);
    }
    rest as u32
}

/// Long division, like on paper, after Donald Knuth. `two` may not be zero.
fn divide(one: &[u32], two: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if compare(one, two) == Ordering::Less {
        return (Vec::new(), one.to_vec());
    }
    if let [only] = two {
        let mut result = one.to_vec();
        let mut rest = vec![divide_small(&mut result, *only)];
        trim(&mut result);
        trim(&mut rest);
        return (result, rest);
    }
    // The highest digit of the divisor has to be big for good guesses.
    let shift = two[two.len() - 1].leading_zeros();
    let two = shift_left(two, shift as usize);
    let mut rest = shift_left(one, shift as usize);
    if rest.len() == one.len() {
        rest.push(0);
    }
    let count = two.len();
    let high = u64::from(two[count - 1]);
    let second = u64::from(two[count - 2]);
    let mut result = vec![0; rest.len() - count];
    for place in (0..result.len()).rev() {
        let top = u64::from(rest[place + count]) << 32 | u64::from(rest[place + count - 1]);
        let mut guess = top / high;
        let mut left = top % high;
        while guess >> 32 > 0 || guess * second > (left << 32 | u64::from(rest[place + count - 2]))
        {
            guess -= 1;
            left += high;
            if left >> 32 > 0 {
                break;
            }
        }
        let mut borrow = 0i64;
        let mut carry = 0u64;
        for (index, &digit) in two.iter().enumerate() {
            let product = guess * u64::from(digit) + carry;
            carry = product >> 32;
            let now = i64::from(rest[place + index]) - borrow - (product & 0xFFFF_FFFF) as i64;
            rest[place + index] = now as u32;
            borrow = i64::from(now < 0);
        }
        let now = i64::from(rest[place + count]) - borrow - carry as i64;
        rest[place + count] = now as u32;
        if now < 0 {
            // The guess was one too high.
            guess -= 1;
            let mut carry = 0;
            for (index, &digit) in two.iter().enumerate() {
                let sum = u64::from(rest[place + index]) + u64::from(digit) + carry;
                rest[place + index] = sum as u32;
                carry = sum >> 32;
            }
            rest[place + count] = rest[place + count].wrapping_add(carry as u32);
        }
        result[place] = guess as u32;
    }
    trim(&mut result);
    trim(&mut rest);
    let rest = shift_right(&rest, shift as usize);
    (result, rest)
}

fn shift_left(digits: &[u32], bits: usize) -> Vec<u32> {
    let mut result = vec![0; bits / 32];
    let part = bits % 32;
    let mut carry = 0;
    for &digit in digits {
        let now = u64::from(digit) << part | carry;
        result.push(now as u32);
        carry = now >> 32;
    }
    result.push(carry as u32);
    trim(&mut result);
    result
}

fn shift_right(digits: &[u32], bits: usize) -> Vec<u32> {
    let whole = bits / 32;
    let part = bits % 32;
    let mut result = Vec::with_capacity(digits.len().saturating_sub(whole));
    for place in whole..digits.len() {
        let next = digits.get(place + 1).copied().unwrap_or(0);
        let both = u64::from(next) << 32 | u64::from(digits[place]);
        result.push((both >> part) as u32);
    }
    trim(&mut result);
    result
}

impl Big {
    pub fn from_parts(is_negative: bool, number: u128) -> Self {
        let mut digits: Vec<u32> = (0..4)
            .map(|place| (number >> (32 * place)) as u32)
            .collect();
        trim(&mut digits);
        Self {
            is_negative: is_negative && !digits.is_empty(),
            digits,
        }
    }

    fn new(is_negative: bool, digits: Vec<u32>) -> Self {
        Self {
            is_negative: is_negative && !digits.is_empty(),
            digits,
        }
    }

    pub fn is_negative(&self) -> bool {
        self.is_negative
    }

    pub fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    pub fn is_odd(&self) -> bool {
        self.digits.first().is_some_and(|digit| digit & 1 == 1)
    }

    pub fn small(&self) -> Option<i64> {
        if self.digits.len() > 2 {
            return None;
        }
        let digit = |place: usize| i128::from(self.digits.get(place).copied().unwrap_or(0));
        let number = digit(1) << 32 | digit(0);
        i64::try_from(if self.is_negative { -number } else { number }).ok()
    }

    /// The number of bits, without the sign.
    pub fn bits(&self) -> usize {
        let last = self
            .digits
            .last()
            .map_or(0, |last| 32 - last.leading_zeros() as usize);
        self.digits.len().saturating_sub(1) * 32 + last
    }

    pub fn ones(&self) -> u32 {
        self.digits.iter().map(|digit| digit.count_ones()).sum()
    }

    /// Only for digits that fit the base.
    pub fn parse(digits: &str, base: u32) -> Self {
        let mut result = Vec::new();
        // As many digits at once as fit.
        let step = match base {
            2 => 31,
            8 => 10,
            16 => 7,
            _ => 5,
        };
        for chunk in digits.as_bytes().chunks(step) {
            let mut add = 0;
            for &byte in chunk {
                add = add * base + (byte as char).to_digit(base).unwrap_or(0);
            }
            let mut carry = u64::from(add);
            let factor = u64::from(base.pow(chunk.len() as u32));
            for digit in &mut result {
                let now = u64::from(*digit) * factor + carry;
                *digit = now as u32;
                carry = now >> 32;
            }
            if carry > 0 {
                result.push(carry as u32);
            }
        }
        Self::new(false, result)
    }

    /// The digits in a base, with small letters, and a minus if it is negative.
    pub fn text(&self, base: u32) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let mut rest = self.digits.clone();
        let mut digits = Vec::new();
        // As many digits at once as fit.
        let mut count = 1;
        while u64::from(base).pow(count + 1) <= u64::from(u32::MAX) {
            count += 1;
        }
        while !rest.is_empty() {
            let mut part = divide_small(&mut rest, base.pow(count));
            trim(&mut rest);
            for _ in 0..count {
                digits.push(char::from_digit(part % base, base).unwrap_or('0'));
                part /= base;
            }
        }
        while digits.last() == Some(&'0') {
            digits.pop();
        }
        if self.is_negative {
            digits.push('-');
        }
        digits.iter().rev().collect()
    }

    pub fn negative(&self) -> Self {
        Self::new(!self.is_negative, self.digits.clone())
    }

    pub fn absolute(&self) -> Self {
        Self::new(false, self.digits.clone())
    }

    pub fn add(&self, other: &Self) -> Self {
        if self.is_negative == other.is_negative {
            return Self::new(self.is_negative, add(&self.digits, &other.digits));
        }
        match compare(&self.digits, &other.digits) {
            Ordering::Less => Self::new(other.is_negative, subtract(&other.digits, &self.digits)),
            _ => Self::new(self.is_negative, subtract(&self.digits, &other.digits)),
        }
    }

    pub fn subtract(&self, other: &Self) -> Self {
        self.add(&other.negative())
    }

    pub fn multiply(&self, other: &Self) -> Self {
        let digits = multiply(&self.digits, &other.digits);
        Self::new(self.is_negative != other.is_negative, digits)
    }

    /// Rounds down, so what is left over has the sign of the divisor. That may not be
    /// zero.
    pub fn divide(&self, other: &Self) -> (Self, Self) {
        let (result, rest) = divide(&self.digits, &other.digits);
        let is_negative = self.is_negative != other.is_negative;
        let mut result = Self::new(is_negative, result);
        let mut rest = Self::new(self.is_negative, rest);
        if is_negative && !rest.is_zero() {
            result = result.subtract(&1.into());
            rest = rest.add(other);
        }
        (result, rest)
    }

    pub fn power(&self, mut power: u64) -> Self {
        let mut result = Self::from(1);
        let mut square = self.clone();
        while power > 0 {
            if power & 1 == 1 {
                result = result.multiply(&square);
            }
            power >>= 1;
            if power > 0 {
                square = square.multiply(&square);
            }
        }
        result
    }

    pub fn shift_left(&self, bits: usize) -> Self {
        Self::new(self.is_negative, shift_left(&self.digits, bits))
    }

    /// Rounds down.
    pub fn shift_right(&self, bits: usize) -> Self {
        let result = Self::new(self.is_negative, shift_right(&self.digits, bits));
        let is_exact = shift_left(&result.digits, bits) == self.digits;
        if self.is_negative && !is_exact {
            return result.subtract(&1.into());
        }
        result
    }

    /// The bits as they would be with endless ones in front of negative numbers.
    fn with_sign(&self, count: usize) -> Vec<u32> {
        let mut digits = self.digits.clone();
        digits.resize(count, 0);
        if self.is_negative {
            let mut carry = true;
            for digit in &mut digits {
                let (now, more) = (!*digit).overflowing_add(carry.into());
                *digit = now;
                carry = more;
            }
        }
        digits
    }

    pub fn bitwise(&self, other: &Self, action: fn(u32, u32) -> u32) -> Self {
        let count = self.digits.len().max(other.digits.len()) + 1;
        let (one, two) = (self.with_sign(count), other.with_sign(count));
        let mut digits: Vec<u32> = one.iter().zip(two).map(|(a, b)| action(*a, b)).collect();
        let is_negative = digits.last().is_some_and(|last| last >> 31 == 1);
        if is_negative {
            let mut carry = true;
            for digit in &mut digits {
                let (now, more) = (!*digit).overflowing_add(carry.into());
                *digit = now;
                carry = more;
            }
        }
        trim(&mut digits);
        Self::new(is_negative, digits)
    }

    /// The nearest float, or nothing if it is too big.
    pub fn float(&self) -> Option<f64> {
        let bits = self.bits();
        if bits > 1024 {
            return None;
        }
        // 64 bits, where the last one says whether there is anything after them.
        let shift = bits.saturating_sub(64);
        let top = shift_right(&self.digits, shift);
        let digit = |place: usize| u64::from(top.get(place).copied().unwrap_or(0));
        let mut number = digit(1) << 32 | digit(0);
        if shift > 0 && shift_left(&top, shift) != self.digits {
            number |= 1;
        }
        let mut result = number as f64;
        for _ in 0..shift {
            result *= 2.0;
        }
        if result.is_infinite() {
            return None;
        }
        Some(if self.is_negative { -result } else { result })
    }

    /// The whole part of a float, which has to be finite.
    pub fn from_float(number: f64) -> Self {
        let bits = number.to_bits();
        let exponent = (bits >> 52 & 0x7FF) as i32 - 1075;
        let digits = Self::from_parts(number < 0.0, ((bits & ((1 << 52) - 1)) | (1 << 52)).into());
        if exponent <= -53 {
            return Self::default();
        }
        if exponent < 0 {
            let whole = shift_right(&digits.digits, -exponent as usize);
            return Self::new(digits.is_negative, whole);
        }
        digits.shift_left(exponent as usize)
    }

    pub fn root(&self) -> Self {
        if self.is_zero() {
            return Self::default();
        }
        // Newton's way, from above.
        let mut guess = Self::from(1).shift_left(self.bits().div_ceil(2));
        loop {
            let next = guess.add(&self.divide(&guess).0).shift_right(1);
            if next.cmp(&guess) != Ordering::Less {
                return guess;
            }
            guess = next;
        }
    }

    pub fn hash(&self) -> u64 {
        let prime = (1u128 << 61) - 1;
        let digits = self.digits.iter().rev();
        let rest = digits.fold(0u128, |rest, digit| {
            ((rest << 32) + u128::from(*digit)) % prime
        });
        if self.is_negative {
            (rest as u64).wrapping_neg()
        } else {
            rest as u64
        }
    }

    /// The lowest bytes first, as many as asked for, or nothing if it does not fit.
    pub fn bytes(&self, count: usize, is_signed: bool) -> Option<Vec<u8>> {
        let room = count * 8;
        let fits = if self.is_negative {
            is_signed && self.add(&1.into()).bits() < room.max(1)
        } else {
            self.bits() + usize::from(is_signed) <= room
        };
        if !fits {
            return None;
        }
        let digits = self.with_sign(count.div_ceil(4) + 1);
        let bytes = digits.iter().flat_map(|digit| digit.to_le_bytes());
        Some(bytes.take(count).collect())
    }

    pub fn from_bytes(bytes: &[u8], is_signed: bool) -> Self {
        let mut digits: Vec<u32> = Vec::new();
        for chunk in bytes.chunks(4) {
            let mut digit = [0; 4];
            digit[..chunk.len()].copy_from_slice(chunk);
            digits.push(u32::from_le_bytes(digit));
        }
        trim(&mut digits);
        let number = Self::new(false, digits);
        if is_signed && bytes.last().is_some_and(|last| last >> 7 == 1) {
            return number.subtract(&Self::from(1).shift_left(bytes.len() * 8));
        }
        number
    }
}

impl PartialOrd for Big {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Big {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.is_negative, other.is_negative) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => compare(&self.digits, &other.digits),
            (true, true) => compare(&other.digits, &self.digits),
        }
    }
}

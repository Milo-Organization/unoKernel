//! Numbers with a point: their math, and how they look.

use alloc::format;
use alloc::string::{String, ToString};

/// The parts of the logarithm of 2.
const LOG2_HIGH: f64 = f64::from_bits(0x3FE6_2E42_FEE0_0000);
const LOG2_LOW: f64 = f64::from_bits(0x3DEA_39EF_3579_3C76);

/// `e` to a power. The one that comes with the compiler is often wrong in the last digit.
pub fn exp(x: f64) -> f64 {
    if x.is_nan() || x > 710.0 {
        return if x.is_nan() { x } else { f64::INFINITY };
    }
    if x < -746.0 {
        return 0.0;
    }
    // x = twos * log(2) + rest + small
    let twos = round_near(x * core::f64::consts::LOG2_E);
    let (high, low) = (x - twos * LOG2_HIGH, twos * LOG2_LOW);
    let rest = high - low;
    let small = (high - rest) - low;
    // The square, and what it loses by rounding.
    let cut = 134_217_729.0 * rest;
    let front = cut - (cut - rest);
    let back = rest - front;
    let square = rest * rest;
    let lost = ((front * front - square) + 2.0 * front * back) + back * back;
    // The parts from the third power on.
    let mut tail = 0.0;
    let mut divider = 6_402_373_705_728_000.0;
    for power in (3..=18).rev() {
        tail = tail * rest + 1.0 / divider;
        divider /= f64::from(power);
    }
    tail *= square * rest;
    let one = 1.0 + rest;
    let one_lost = rest - (one - 1.0);
    let two = one + square / 2.0;
    let two_lost = square / 2.0 - (two - one);
    let result = two + (one_lost + two_lost + tail + lost / 2.0 + small + rest * small);
    let twos = twos as i32;
    // In two steps, because 2 to the power alone can be too big or too small.
    let half = twos / 2;
    result * two_to(half) * two_to(twos - half)
}

fn round_near(x: f64) -> f64 {
    (x + if x < 0.0 { -0.5 } else { 0.5 }) as i64 as f64
}

/// Only for powers that are normal numbers.
fn two_to(power: i32) -> f64 {
    f64::from_bits(((power + 1023) as u64) << 52)
}

// These come with the compiler, for programs without a system library.
unsafe extern "C" {
    pub safe fn exp2(x: f64) -> f64;
    pub safe fn expm1(x: f64) -> f64;
    pub safe fn log(x: f64) -> f64;
    pub safe fn log2(x: f64) -> f64;
    pub safe fn log10(x: f64) -> f64;
    pub safe fn log1p(x: f64) -> f64;
    pub safe fn pow(x: f64, y: f64) -> f64;
    pub safe fn sqrt(x: f64) -> f64;
    pub safe fn cbrt(x: f64) -> f64;
    pub safe fn hypot(x: f64, y: f64) -> f64;
    pub safe fn sin(x: f64) -> f64;
    pub safe fn cos(x: f64) -> f64;
    pub safe fn tan(x: f64) -> f64;
    pub safe fn asin(x: f64) -> f64;
    pub safe fn acos(x: f64) -> f64;
    pub safe fn atan(x: f64) -> f64;
    pub safe fn atan2(y: f64, x: f64) -> f64;
    pub safe fn sinh(x: f64) -> f64;
    pub safe fn cosh(x: f64) -> f64;
    pub safe fn tanh(x: f64) -> f64;
    pub safe fn asinh(x: f64) -> f64;
    pub safe fn acosh(x: f64) -> f64;
    pub safe fn erf(x: f64) -> f64;
    pub safe fn erfc(x: f64) -> f64;
    pub safe fn tgamma(x: f64) -> f64;
    pub safe fn floor(x: f64) -> f64;
    pub safe fn ceil(x: f64) -> f64;
    pub safe fn trunc(x: f64) -> f64;
    pub safe fn fma(x: f64, y: f64, z: f64) -> f64;
}

pub fn atanh(x: f64) -> f64 {
    0.5 * log1p(2.0 * x / (1.0 - x))
}

/// The logarithm of the gamma function, by Stirling's series.
pub fn log_gamma(x: f64) -> f64 {
    use core::f64::consts::PI;
    if x <= 0.0 && floor(x) == x {
        return f64::INFINITY;
    }
    if x < 0.5 {
        return log(PI / sin(PI * x).abs()) - log_gamma(1.0 - x);
    }
    if x == 1.0 || x == 2.0 {
        return 0.0;
    }
    if x < 100.0 {
        return log(tgamma(x));
    }
    let one = 1.0 / (x * x);
    let series = (1.0 / 12.0 - one * (1.0 / 360.0 - one * (1.0 / 1260.0 - one / 1680.0))) / x;
    (x - 0.5) * log(x) - x + 0.5 * log(2.0 * PI) + series
}

/// Rounds to the nearest whole number, and to an even one from the middle.
pub fn round_even(x: f64) -> f64 {
    if x.abs() >= 4_503_599_627_370_496.0 || x.is_nan() {
        return x;
    }
    let below = floor(x);
    let rest = x - below;
    let is_up = rest > 0.5 || (rest == 0.5 && below % 2.0 != 0.0);
    let result = if is_up { below + 1.0 } else { below };
    result.copysign(x)
}

/// What is left over with the sign of the divisor, and how often it fits.
pub fn divide(left: f64, right: f64) -> (f64, f64) {
    let mut rest = left % right;
    if rest != 0.0 && (rest < 0.0) != (right < 0.0) {
        rest += right;
    }
    if rest == 0.0 {
        rest = 0.0f64.copysign(right);
    }
    let whole = (left - rest) / right;
    let mut result = floor(whole);
    if whole - result > 0.5 {
        result += 1.0;
    }
    if whole == 0.0 {
        result = 0.0f64.copysign(left / right);
    }
    (result, rest)
}

/// Splits a number into a part from 0.5 to 1, and a power of two.
pub fn split(x: f64) -> (f64, i32) {
    if x == 0.0 || !x.is_finite() {
        return (x, 0);
    }
    let bits = x.to_bits();
    let exponent = (bits >> 52 & 0x7FF) as i32;
    if exponent == 0 {
        // Very small ones have fewer digits.
        let (part, power) = split(x * 18_446_744_073_709_551_616.0);
        return (part, power - 64);
    }
    (
        f64::from_bits(bits & !(0x7FF << 52) | 1022 << 52),
        exponent - 1022,
    )
}

/// The other way: `x` times a power of two.
pub fn join(mut x: f64, mut power: i32) -> f64 {
    while power > 1000 {
        x *= power_of_two(1000);
        power -= 1000;
        if !x.is_finite() {
            return x;
        }
    }
    while power < -1000 {
        x *= power_of_two(-1000);
        power += 1000;
        if x == 0.0 {
            return x;
        }
    }
    x * power_of_two(power)
}

fn power_of_two(power: i32) -> f64 {
    f64::from_bits(((power + 1023) as u64) << 52)
}

fn special(x: f64) -> Option<&'static str> {
    if x.is_nan() {
        Some("nan")
    } else if x.is_infinite() {
        Some(if x < 0.0 { "-inf" } else { "inf" })
    } else {
        None
    }
}

/// The digits of a number like `1.5e3`, and its exponent.
fn digits_of(text: &str) -> (String, i32) {
    let (digits, exponent) = text.split_once('e').unwrap_or((text, "0"));
    let digits = digits.chars().filter(char::is_ascii_digit).collect();
    (digits, exponent.parse().unwrap_or(0))
}

/// The shortest text that means exactly this number.
pub fn show(x: f64) -> String {
    if let Some(text) = special(x) {
        return text.into();
    }
    let sign = if x.is_sign_negative() { "-" } else { "" };
    let (digits, exponent) = digits_of(&format!("{:e}", x.abs()));
    let text = if (-4..16).contains(&exponent) {
        plain(&digits, exponent, true)
    } else {
        with_exponent(&digits, exponent)
    };
    format!("{sign}{text}")
}

/// Digits without an exponent.
fn plain(digits: &str, exponent: i32, has_point: bool) -> String {
    if exponent < 0 {
        let zeros = "0".repeat((-exponent - 1) as usize);
        return format!("0.{zeros}{digits}");
    }
    let whole = exponent as usize + 1;
    if digits.len() > whole {
        return format!("{}.{}", &digits[..whole], &digits[whole..]);
    }
    let zeros = "0".repeat(whole - digits.len());
    let end = if has_point { ".0" } else { "" };
    format!("{digits}{zeros}{end}")
}

fn with_exponent(digits: &str, exponent: i32) -> String {
    let sign = if exponent < 0 { '-' } else { '+' };
    let exponent = exponent.unsigned_abs();
    if digits.len() == 1 {
        return format!("{digits}e{sign}{exponent:02}");
    }
    format!("{}.{}e{sign}{exponent:02}", &digits[..1], &digits[1..])
}

/// Text for the formats `e`, `f`, `g` and `%`, without a sign. `is_alternate` keeps the
/// point, and zeros at the end.
pub fn format(x: f64, kind: char, precision: usize, is_alternate: bool) -> String {
    let x = x.abs();
    let is_large = kind.is_ascii_uppercase();
    let text = if let Some(text) = special(x) {
        text.to_string()
    } else {
        match kind.to_ascii_lowercase() {
            'e' => {
                let text = format!("{x:.precision$e}");
                let (digits, exponent) = digits_of(&text);
                let text = with_exponent(&digits, exponent);
                if is_alternate && precision == 0 {
                    text.replacen('e', ".e", 1)
                } else {
                    text
                }
            }
            'g' => {
                let count = precision.max(1);
                let (digits, exponent) = digits_of(&format!("{x:.*e}", count - 1));
                let digits = if is_alternate {
                    digits.as_str()
                } else {
                    match digits.trim_end_matches('0') {
                        "" => "0",
                        digits => digits,
                    }
                };
                if exponent < -4 || exponent >= count as i32 {
                    with_exponent(digits, exponent)
                } else {
                    plain(digits, exponent, false)
                }
            }
            '%' => format!("{:.precision$}%", Hundred(x)),
            _ if is_alternate && precision == 0 => format!("{x:.0}."),
            _ => format!("{x:.precision$}"),
        }
    };
    if is_large { text.to_uppercase() } else { text }
}

struct Hundred(f64);

impl core::fmt::Display for Hundred {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        (self.0 * 100.0).fmt(formatter)
    }
}

/// Without a kind, but with a precision, numbers look like `g`, but keep their point.
pub fn format_short(x: f64, precision: usize) -> String {
    if special(x).is_some() {
        return format(x, 'g', precision, false);
    }
    let count = precision.max(1);
    let (digits, exponent) = digits_of(&format!("{:.*e}", count - 1, x.abs()));
    let digits = match digits.trim_end_matches('0') {
        "" => "0",
        digits => digits,
    };
    if exponent < -4 || exponent >= count as i32 {
        with_exponent(digits, exponent)
    } else {
        plain(digits, exponent, true)
    }
}

/// Reads a number, with spaces around it and `_` between digits.
pub fn parse(text: &str) -> Option<f64> {
    let text = text.trim();
    let bytes = text.as_bytes();
    let mut clean = String::with_capacity(text.len());
    for (place, letter) in text.char_indices() {
        if letter == '_' {
            let is_digit = |place: usize| bytes.get(place).is_some_and(u8::is_ascii_digit);
            if place == 0 || !is_digit(place - 1) || !is_digit(place + 1) {
                return None;
            }
        } else {
            clean.push(letter.to_ascii_lowercase());
        }
    }
    let number = clean.trim_start_matches(['+', '-']);
    if clean.len() - number.len() > 1 {
        return None;
    }
    let is_negative = clean.starts_with('-');
    let value = match number {
        "inf" | "infinity" => f64::INFINITY,
        "nan" => f64::NAN,
        _ if number.starts_with(|first: char| first.is_ascii_digit() || first == '.') => {
            number.parse().ok()?
        }
        _ => return None,
    };
    Some(if is_negative { -value } else { value })
}

/// Rounds to some digits after the point, or before it.
pub fn round_to(x: f64, digits: i64) -> f64 {
    if !x.is_finite() || digits > 323 {
        return x;
    }
    if digits < -308 {
        return 0.0f64.copysign(x);
    }
    if digits >= 0 {
        return format!("{x:.*}", digits as usize).parse().unwrap_or(x);
    }
    let factor = pow(10.0, -digits as f64);
    round_even(x / factor) * factor
}

/// The same as for a whole number of the same size.
pub fn hash(x: f64) -> u64 {
    const BITS: u32 = 61;
    const PRIME: u64 = (1 << BITS) - 1;
    if x.is_infinite() {
        return if x > 0.0 {
            314_159
        } else {
            (-314_159i64) as u64
        };
    }
    let (mut part, mut power) = split(x.abs());
    let mut hash = 0u64;
    while part != 0.0 {
        hash = (hash << 28) & PRIME | hash >> (BITS - 28);
        part *= f64::from(1 << 28);
        power -= 28;
        let digit = part as u64;
        part -= digit as f64;
        hash += digit;
        if hash >= PRIME {
            hash -= PRIME;
        }
    }
    let power = power.rem_euclid(BITS as i32) as u32;
    if power > 0 {
        hash = (hash << power) & PRIME | hash >> (BITS - power);
    }
    if x < 0.0 { hash.wrapping_neg() } else { hash }
}

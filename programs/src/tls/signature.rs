//! Checks signatures, which show that something comes from whoever has the secret
//! part of a key. There are two kinds: RSA, and ECDSA with the curves P-256 and
//! P-384.

use super::hash::{Digest, Hasher, Kind};
use super::modulus::{self, Modulus, Number, from_bytes, is_less, is_set, is_zero};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    P256,
    P384,
}

/// The part of a key that everyone may know.
#[derive(Clone, Copy, Debug)]
pub enum Key<'a> {
    Rsa {
        modulus: &'a [u8],
        exponent: &'a [u8],
    },
    /// Both coordinates, one after the other.
    Curve(Curve, &'a [u8]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// The older way for RSA, which certificates still use.
    Pkcs(Kind),
    /// The newer way for RSA.
    Pss(Kind),
    Ecdsa(Kind),
}

/// The largest signature, in bytes.
const MAX_SIZE: usize = 512;

impl Key<'_> {
    /// Did someone with the secret part of the key sign this?
    pub fn has_signed(&self, method: Method, parts: &[&[u8]], signature: &[u8]) -> bool {
        self.check(method, parts, signature).is_some()
    }

    fn check(&self, method: Method, parts: &[&[u8]], signature: &[u8]) -> Option<()> {
        match (*self, method) {
            (Self::Rsa { modulus, exponent }, Method::Pkcs(kind) | Method::Pss(kind)) => {
                let digest = kind.of(parts);
                let modulus = modulus.trim_prefix(&[0]);
                let mut buffer = [0; MAX_SIZE];
                let message = buffer.get_mut(..modulus.len())?;
                // Shorter keys are not safe any more.
                match modulus.len() {
                    256 => open_rsa::<32>(modulus, exponent, signature, message)?,
                    257..=384 => open_rsa::<48>(modulus, exponent, signature, message)?,
                    385..=512 => open_rsa::<64>(modulus, exponent, signature, message)?,
                    _ => return None,
                }
                let is_right = if method == Method::Pkcs(kind) {
                    is_pkcs(message, kind, &digest)
                } else {
                    let bits = 8 * modulus.len() - modulus[0].leading_zeros() as usize;
                    is_pss(message, bits, kind, &digest)?
                };
                is_right.then_some(())
            }
            (Self::Curve(curve, point), Method::Ecdsa(kind)) => {
                let digest = kind.of(parts);
                match curve {
                    Curve::P256 => check_curve::<4>(&P256, point, &digest, signature),
                    Curve::P384 => check_curve::<6>(&P384, point, &digest, signature),
                }
            }
            _ => None,
        }
    }
}

/// Undoes what the secret part of the key did.
fn open_rsa<const N: usize>(
    modulus: &[u8],
    exponent: &[u8],
    signature: &[u8],
    message: &mut [u8],
) -> Option<()> {
    let modulus = Modulus::<N>::new(from_bytes(modulus)?)?;
    let [exponent] = from_bytes::<1>(exponent)?;
    let number = from_bytes(signature)?;
    let is_usual = signature.len() == message.len() && is_less(&number, &modulus.value);
    if !is_usual || exponent < 3 || exponent.is_multiple_of(2) {
        return None;
    }
    let result = modulus.leave(&modulus.power(&modulus.enter(&number), &[exponent]));
    for (place, byte) in message.iter_mut().rev().enumerate() {
        *byte = (result[place / 8] >> (place % 8 * 8)) as u8;
    }
    Some(())
}

/// It has to be 0, 1, many times 255, 0, the name of the checksum, and then the
/// checksum. Anything else could be a trick.
fn is_pkcs(message: &[u8], kind: Kind, digest: &[u8]) -> bool {
    let size = digest.len() as u8;
    let number = match kind {
        Kind::Sha256 => 1,
        Kind::Sha384 => 2,
        Kind::Sha512 => 3,
    };
    let name = [
        0x30,
        0x31 - 0x20 + size,
        0x30,
        0x0D,
        0x06,
        0x09,
        0x60,
        0x86,
        0x48,
        0x01,
        0x65,
        0x03,
        0x04,
        0x02,
        number,
        0x05,
        0x00,
        0x04,
        size,
    ];
    let Some(rest) = message
        .strip_suffix(digest)
        .and_then(|rest| rest.strip_suffix(&name))
    else {
        return false;
    };
    let Some(filler) = rest
        .strip_prefix(&[0, 1])
        .and_then(|rest| rest.strip_suffix(&[0]))
    else {
        return false;
    };
    filler.len() >= 8 && filler.iter().all(|&byte| byte == 255)
}

/// Here the checksum gets mixed with random numbers, which are in the message
/// too. `bits` is the size of the modulus.
fn is_pss(message: &mut [u8], bits: usize, kind: Kind, digest: &[u8]) -> Option<bool> {
    let unused = 8 * message.len() - (bits - 1);
    let message = if unused == 8 {
        let (&mut first, rest) = message.split_first_mut()?;
        if first != 0 {
            return Some(false);
        }
        rest
    } else {
        message
    };
    let unused = unused % 8;
    let size = digest.len();
    let (&mut last, message) = message.split_last_mut()?;
    let hidden_size = message.len().checked_sub(size)?;
    let (hidden, code) = message.split_at_mut(hidden_size);
    let salt = hidden.len().checked_sub(size + 1)?;
    if last != 0xBC || hidden[0].leading_zeros() < unused as u32 {
        return Some(false);
    }
    for (chunk, count) in hidden.chunks_mut(size).zip(0u32..) {
        let mask = kind.of(&[code, &count.to_be_bytes()]);
        for (byte, mask) in chunk.iter_mut().zip(&*mask) {
            *byte ^= mask;
        }
    }
    hidden[0] &= 0xFF >> unused;
    let is_filled = hidden[..salt].iter().all(|&byte| byte == 0) && hidden[salt] == 1;
    let mut hasher = Hasher::new(kind);
    for part in [&[0; 8], digest, &hidden[salt + 1..]] {
        hasher.add(part);
    }
    Some(is_filled && *hasher.finish() == *code)
}

/// All points where y² = x³ - 3x + b, and one of them to start from.
struct Parameters {
    /// All coordinates are below this.
    size: &'static str,
    /// So many steps from the start lead back to it.
    order: &'static str,
    b: &'static str,
    x: &'static str,
    y: &'static str,
}

const P256: Parameters = Parameters {
    size: "ffffffff00000001000000000000000000000000ffffffffffffffffffffffff",
    order: "ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551",
    b: "5ac635d8aa3a93e7b3ebbd55769886bc651d06b0cc53b0f63bce3c3e27d2604b",
    x: "6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296",
    y: "4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5",
};

const P384: Parameters = Parameters {
    size: "fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffeffffffff0000000000000000ffffffff",
    order: "ffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973",
    b: "b3312fa7e23ee7e4988e056be3f82d19181d9c6efe8141120314088f5013875ac656398d8a2ed19d2a85c8edd3ec2aef",
    x: "aa87ca22be8b05378eb1c71ef320ad746e1d3b628ba79b9859f741e082542a385502f25dbf55296c3a545e3872760ab7",
    y: "3617de4a96262c6f5d9e98bf9292dc29f8f41dbd289a147ce9da3113b5f0b8c00a60b1ce1d7e819d7a431d7c90ea0e5f",
};

fn from_hex<const N: usize>(text: &str) -> Number<N> {
    let mut number = [0; N];
    for (word, digits) in number.iter_mut().rev().zip(text.as_bytes().chunks(16)) {
        for digit in digits {
            *word = *word << 4 | u64::from((*digit as char).to_digit(16).unwrap_or(0));
        }
    }
    number
}

/// The coordinates are x / z² and y / z³. The point at infinity has zero for z.
#[derive(Clone, Copy)]
struct Point<const N: usize> {
    x: Number<N>,
    y: Number<N>,
    z: Number<N>,
}

impl<const N: usize> Point<N> {
    fn double(&self, field: &Modulus<N>) -> Self {
        let times = |a: &Number<N>, b: &Number<N>| field.multiply(a, b);
        let twice = |a: &Number<N>| field.add(a, a);
        let z_square = times(&self.z, &self.z);
        let y_square = times(&self.y, &self.y);
        let middle = times(&self.x, &y_square);
        let slope = times(
            &field.subtract(&self.x, &z_square),
            &field.add(&self.x, &z_square),
        );
        let slope = field.add(&slope, &twice(&slope));
        let four = twice(&twice(&middle));
        let x = field.subtract(&times(&slope, &slope), &twice(&four));
        let y_fourth = times(&y_square, &y_square);
        let eight = twice(&twice(&twice(&y_fourth)));
        let y = field.subtract(&times(&slope, &field.subtract(&four, &x)), &eight);
        let z = twice(&times(&self.y, &self.z));
        Self { x, y, z }
    }

    fn add(&self, other: &Self, field: &Modulus<N>) -> Self {
        if is_zero(&self.z) {
            return *other;
        }
        if is_zero(&other.z) {
            return *self;
        }
        let times = |a: &Number<N>, b: &Number<N>| field.multiply(a, b);
        let own_square = times(&self.z, &self.z);
        let other_square = times(&other.z, &other.z);
        let x1 = times(&self.x, &other_square);
        let x2 = times(&other.x, &own_square);
        let y1 = times(&self.y, &times(&other_square, &other.z));
        let y2 = times(&other.y, &times(&own_square, &self.z));
        let across = field.subtract(&x2, &x1);
        let up = field.subtract(&y2, &y1);
        if is_zero(&across) && is_zero(&up) {
            return self.double(field);
        }
        let square = times(&across, &across);
        let cube = times(&square, &across);
        let middle = times(&x1, &square);
        let x = field.subtract(
            &field.subtract(&times(&up, &up), &cube),
            &field.add(&middle, &middle),
        );
        let y = field.subtract(
            &times(&up, &field.subtract(&middle, &x)),
            &times(&y1, &cube),
        );
        // This is zero for opposite points, which is right.
        let z = times(&across, &times(&self.z, &other.z));
        Self { x, y, z }
    }
}

fn check_curve<const N: usize>(
    curve: &Parameters,
    point: &[u8],
    digest: &Digest,
    signature: &[u8],
) -> Option<()> {
    let field = Modulus::<N>::new(from_hex(curve.size))?;
    let order = Modulus::<N>::new(from_hex(curve.order))?;
    let start = Point {
        x: field.enter(&from_hex(curve.x)),
        y: field.enter(&from_hex(curve.y)),
        z: field.one,
    };

    let (x, y) = point.split_at_checked(8 * N)?;
    let (x, y) = (from_bytes(x)?, from_bytes(y)?);
    if !is_less(&x, &field.value) || !is_less(&y, &field.value) {
        return None;
    }
    let key = Point {
        x: field.enter(&x),
        y: field.enter(&y),
        z: field.one,
    };
    // Otherwise someone could choose a point that makes this easy.
    let square = field.multiply(&key.x, &key.x);
    let three = field.enter(&modulus::from_small(3));
    let right = field.multiply(&field.subtract(&square, &three), &key.x);
    let right = field.add(&right, &field.enter(&from_hex(curve.b)));
    if field.multiply(&key.y, &key.y) != right {
        return None;
    }

    let (r, s) = super::der::two_numbers(signature)?;
    let (r, s) = (from_bytes::<N>(r)?, from_bytes::<N>(s)?);
    for number in [&r, &s] {
        if is_zero(number) || !is_less(number, &order.value) {
            return None;
        }
    }
    let digest = from_bytes::<N>(&digest[..digest.len().min(8 * N)])?;
    let inverse = order.invert(&order.enter(&s));
    // Only one of the two is prepared, so the results are not.
    let digest = order.add(&digest, &[0; N]);
    let for_start = order.multiply(&digest, &inverse);
    let for_key = order.multiply(&r, &inverse);

    let both = start.add(&key, &field);
    let mut sum = Point {
        x: field.one,
        y: field.one,
        z: [0; N],
    };
    for bit in (0..64 * N).rev() {
        sum = sum.double(&field);
        match (is_set(&for_start, bit), is_set(&for_key, bit)) {
            (true, true) => sum = sum.add(&both, &field),
            (true, false) => sum = sum.add(&start, &field),
            (false, true) => sum = sum.add(&key, &field),
            (false, false) => {}
        }
    }
    if is_zero(&sum.z) {
        return None;
    }
    // Compares x with r, or with what r was before dividing by the order.
    let z_square = field.multiply(&sum.z, &sum.z);
    let is_same = |r: &Number<N>| {
        is_less(r, &field.value) && field.multiply(&field.enter(r), &z_square) == sum.x
    };
    let (larger, is_over) = modulus::add(&r, &order.value);
    (is_same(&r) || !is_over && is_same(&larger)).then_some(())
}

//! Certificates, in which someone says that a key belongs to a name. A program
//! trusts a few of those who say so, the roots. They can let others do it too, so
//! a server sends a chain that has to end at a root.

use super::Problem;
use super::der::{BITS, BYTES, NAME, NUMBER, Reader};
use super::hash::Kind;
use super::signature::{Curve, Key, Method};
use core::net::Ipv4Addr;

/// The roots, from a list that Mozilla keeps. `tools/make-roots.py` makes this
/// file. Each root has its name and its key, both after their lengths.
static ROOTS: &[u8] = include_bytes!("../../assets/roots.bin");

/// How many of them a server can send.
pub const MAX_CHAIN: usize = 10;
/// Bad chains could otherwise keep us busy forever.
const MAX_CHECKS: usize = 24;
const MAX_DEPTH: usize = 6;

pub struct Certificate<'a> {
    /// The part that the signature is for.
    signed: &'a [u8],
    method: Method,
    signature: &'a [u8],
    issuer: &'a [u8],
    subject: &'a [u8],
    /// When it is valid, in seconds since 1970.
    from: u64,
    until: u64,
    pub key: Key<'a>,
    /// The names that it is for.
    names: Reader<'a>,
    /// May it vouch for others?
    is_authority: bool,
    /// How many others may be between it and the last one.
    max_between: usize,
    is_for_servers: bool,
}

impl<'a> Certificate<'a> {
    /// Returns nothing if something is wrong, or if it has a condition that we do
    /// not know.
    pub fn parse(data: &'a [u8]) -> Option<Self> {
        let mut outer = Reader(data);
        let mut all = outer.list()?;
        let signed = all.whole()?;
        let method_name = all.whole()?;
        let signature = all.bits()?;
        if !outer.is_empty() || !all.is_empty() {
            return None;
        }

        let mut content = Reader(signed).list()?;
        // Only version 3 has conditions.
        if content.take(0xA0)? != [NUMBER, 1, 2] {
            return None;
        }
        content.take(NUMBER)?;
        if content.whole()? != method_name {
            return None;
        }
        let issuer = content.whole()?;
        let mut times = content.list()?;
        let (from, until) = (read_time(&mut times)?, read_time(&mut times)?);
        let subject = content.whole()?;
        let key = read_key(content.whole()?)?;
        // Two numbers that nobody uses any more.
        content.take(0x81);
        content.take(0x82);

        let mut certificate = Self {
            signed,
            method: read_method(method_name)?,
            signature,
            issuer,
            subject,
            from,
            until,
            key,
            names: Reader(&[]),
            is_authority: false,
            max_between: usize::MAX,
            is_for_servers: true,
        };
        if let Some(conditions) = content.take(0xA3) {
            let mut conditions = Reader(conditions).list()?;
            let mut can_sign = true;
            while !conditions.is_empty() {
                certificate.read_condition(conditions.list()?, &mut can_sign)?;
            }
            certificate.is_authority &= can_sign;
        }
        content.is_empty().then_some(certificate)
    }

    fn read_condition(&mut self, mut condition: Reader<'a>, can_sign: &mut bool) -> Option<()> {
        let name = condition.take(NAME)?;
        let is_critical = match condition.take(1) {
            Some(value) => value == [0xFF],
            None => false,
        };
        let mut content = Reader(condition.take(BYTES)?);
        match name {
            // Whether it can vouch for others.
            [0x55, 0x1D, 0x13] => {
                let mut content = content.list()?;
                self.is_authority = content.take(1) == Some(&[0xFF]);
                if let Some(number) = content.take(NUMBER) {
                    let &[number @ 0..=0x7F] = number else {
                        return None;
                    };
                    self.max_between = number.into();
                }
            }
            // What the key is for. The sixth bit is for signing certificates.
            [0x55, 0x1D, 0x0F] => {
                *can_sign = content.take(BITS)?.get(1)? & 0x04 != 0;
            }
            [0x55, 0x1D, 0x11] => self.names = content.list()?,
            [0x55, 0x1D, 0x25] => {
                let mut purposes = content.list()?;
                self.is_for_servers = false;
                while !purposes.is_empty() {
                    let purpose = purposes.take(NAME)?;
                    self.is_for_servers |=
                        purpose == [0x2B, 6, 1, 5, 5, 7, 3, 1] || purpose == [0x55, 0x1D, 0x25, 0];
                }
            }
            // Which names it can vouch for. It is safer to not trust these at all
            // than to get that wrong.
            [0x55, 0x1D, 0x1E] => return None,
            _ if is_critical => return None,
            _ => {}
        }
        Some(())
    }

    fn is_valid_at(&self, now: u64) -> bool {
        // The clock can be in any time zone.
        const DAY: u64 = 24 * 60 * 60;
        now + DAY >= self.from && now <= self.until + DAY
    }

    fn is_signed_by(&self, key: &Key) -> bool {
        key.has_signed(self.method, &[self.signed], self.signature)
    }

    /// Is it for the server with this name or address?
    fn is_for(&self, host: &str) -> bool {
        let host = host.strip_suffix('.').unwrap_or(host);
        let address = host.parse::<Ipv4Addr>().ok();
        let mut names = self.names;
        while let Some((kind, name)) = names.next() {
            let is_same = match (kind, address) {
                (0x82, None) => str::from_utf8(name).is_ok_and(|name| is_match(name, host)),
                (0x87, Some(address)) => name == address.octets(),
                _ => false,
            };
            if is_same {
                return true;
            }
        }
        false
    }
}

/// Names can start with "*." for exactly one more part.
fn is_match(name: &str, host: &str) -> bool {
    if let Some(parent) = name.strip_prefix("*.") {
        let is_specific = parent.contains('.');
        return is_specific
            && host.split_once('.').is_some_and(|(first, rest)| {
                !first.is_empty() && rest.eq_ignore_ascii_case(parent)
            });
    }
    !host.is_empty() && name.eq_ignore_ascii_case(host)
}

fn read_method(name: &[u8]) -> Option<Method> {
    let mut content = Reader(name).list()?;
    match content.take(NAME)? {
        [0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, number] => match number {
            11 => Some(Method::Pkcs(Kind::Sha256)),
            12 => Some(Method::Pkcs(Kind::Sha384)),
            13 => Some(Method::Pkcs(Kind::Sha512)),
            _ => None,
        },
        [0x2A, 0x86, 0x48, 0xCE, 0x3D, 4, 3, number] => match number {
            2 => Some(Method::Ecdsa(Kind::Sha256)),
            3 => Some(Method::Ecdsa(Kind::Sha384)),
            4 => Some(Method::Ecdsa(Kind::Sha512)),
            _ => None,
        },
        _ => None,
    }
}

fn read_key(data: &[u8]) -> Option<Key<'_>> {
    let mut content = Reader(data).list()?;
    let mut kind = content.list()?;
    let bits = content.bits()?;
    match kind.take(NAME)? {
        [0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, 1] => {
            let (modulus, exponent) = super::der::two_numbers(bits)?;
            // Shorter ones are not safe any more. The first byte can be a zero.
            (modulus.len() >= 256).then_some(Key::Rsa { modulus, exponent })
        }
        [0x2A, 0x86, 0x48, 0xCE, 0x3D, 2, 1] => {
            let curve = match kind.take(NAME)? {
                [0x2A, 0x86, 0x48, 0xCE, 0x3D, 3, 1, 7] => Curve::P256,
                [0x2B, 0x81, 4, 0, 0x22] => Curve::P384,
                _ => return None,
            };
            // Both coordinates are there after a four.
            bits.strip_prefix(&[4])
                .map(|point| Key::Curve(curve, point))
        }
        _ => None,
    }
}

/// Like "261224105800Z", or with four digits for the year.
fn read_time(times: &mut Reader) -> Option<u64> {
    let (kind, text) = times.next()?;
    let digits = text.strip_suffix(b"Z")?;
    let mut numbers = [0; 6];
    let (century, digits) = match (kind, digits.len()) {
        (0x17, 12) => (None, digits),
        (0x18, 14) => (Some(two_digits(digits)?), &digits[2..]),
        _ => return None,
    };
    for (number, digits) in numbers.iter_mut().zip(digits.chunks(2)) {
        *number = two_digits(digits)?;
    }
    let [year, month, day, hour, minute, second] = numbers;
    let century = century.unwrap_or(if year < 50 { 20 } else { 19 });
    let days = super::days::day_number(century * 100 + year, month, day)?;
    (hour < 24 && minute < 60 && second < 60)
        .then_some(((days * 24 + hour) * 60 + minute) * 60 + second)
}

fn two_digits(text: &[u8]) -> Option<u64> {
    let digit = |byte: u8| byte.is_ascii_digit().then(|| u64::from(byte - b'0'));
    Some(digit(text[0])? * 10 + digit(text[1])?)
}

/// Every root's name and key.
fn roots() -> impl Iterator<Item = (&'static [u8], &'static [u8])> {
    let mut rest = ROOTS;
    let mut take = move || {
        let (length, after) = rest.split_first_chunk()?;
        let (part, after) = after.split_at_checked(u16::from_be_bytes(*length).into())?;
        rest = after;
        Some(part)
    };
    core::iter::from_fn(move || Some((take()?, take()?)))
}

/// Checks everything that a server has sent, and returns its own certificate,
/// which is the first one. `now` is in seconds since 1970.
pub fn verify<'a>(chain: &[&'a [u8]], host: &str, now: u64) -> Result<Certificate<'a>, Problem> {
    let first = chain.first().ok_or(Problem::Broken)?;
    let own = Certificate::parse(first).ok_or(Problem::UnknownCertificate)?;
    if !own.is_for(host) {
        return Err(Problem::OtherName);
    }
    if !own.is_valid_at(now) {
        return Err(Problem::WrongTime);
    }
    let is_trusted = own.is_for_servers && is_trusted(&own, &chain[1..], now, 0, &mut 0);
    is_trusted.then_some(own).ok_or(Problem::Untrusted)
}

/// Looks for a way from this certificate to a root. There are `depth` others
/// between it and the one of the server.
pub fn is_trusted(
    certificate: &Certificate,
    others: &[&[u8]],
    now: u64,
    depth: usize,
    checks: &mut usize,
) -> bool {
    let is_signed_by = |key: &Key, checks: &mut usize| {
        *checks += 1;
        *checks <= MAX_CHECKS && certificate.is_signed_by(key)
    };
    for (name, key) in roots() {
        if name == certificate.issuer && read_key(key).is_some_and(|key| is_signed_by(&key, checks))
        {
            return true;
        }
    }
    depth < MAX_DEPTH
        && others.iter().any(|other| {
            Certificate::parse(other).is_some_and(|other| {
                other.subject == certificate.issuer
                    && other.is_authority
                    && other.is_for_servers
                    && other.max_between >= depth
                    && other.is_valid_at(now)
                    && is_signed_by(&other.key, checks)
                    && is_trusted(&other, others, now, depth + 1, checks)
            })
        })
}

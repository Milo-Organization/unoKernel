//! The start of a secure connection: both sides agree on keys, and the server
//! proves who it is.

use super::certificate::{self, MAX_CHAIN};
use super::exchange::{self, exchange};
use super::hash::{Digest, Hasher, Kind, derive, sign};
use super::signature::Method;
use super::{ALERT, CHANGE, HANDSHAKE, HEADER, Keys, Problem, Records, Suite};
use core::net::Ipv4Addr;
use core::ops::Range;

/// The kinds of messages.
const CLIENT_HELLO: u8 = 1;
const SERVER_HELLO: u8 = 2;
const MORE: u8 = 8;
const CERTIFICATE: u8 = 11;
const REQUEST: u8 = 13;
const PROOF: u8 = 15;
const FINISHED: u8 = 20;

/// The number of X25519.
const EXCHANGE: [u8; 2] = [0, 0x1D];
const TLS_1_3: [u8; 2] = [3, 4];

/// Enough for all messages of a server together.
const MAX_MESSAGES: usize = 48 * 1024;

/// Text that gets longer.
struct Writer {
    data: [u8; 768],
    length: usize,
}

impl Writer {
    fn add(&mut self, data: &[u8]) {
        self.data[self.length..][..data.len()].copy_from_slice(data);
        self.length += data.len();
    }

    /// Puts the length of what `write` adds before it, in so many bytes.
    fn add_sized(&mut self, bytes: usize, write: impl FnOnce(&mut Self)) {
        let start = self.length;
        self.length += bytes;
        write(self);
        let length = (self.length - start - bytes).to_be_bytes();
        self.data[start..start + bytes].copy_from_slice(&length[length.len() - bytes..]);
    }

    fn add_extension(&mut self, number: u8, write: impl FnOnce(&mut Self)) {
        self.add(&[0, number]);
        self.add_sized(2, write);
    }
}

/// Takes the lengths apart that `Writer` puts together.
#[derive(Clone, Copy)]
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn sized(&mut self, bytes: usize) -> Option<&'a [u8]> {
        let length = self.take(bytes)?;
        self.take(
            length
                .iter()
                .fold(0, |sum, &byte| sum << 8 | usize::from(byte)),
        )
    }
}

/// The kind and the content of the first message, if all of it is there.
fn split(data: &[u8]) -> Option<(u8, &[u8])> {
    let mut reader = Reader(data);
    Some((reader.take(1)?[0], reader.sized(3)?))
}

/// All messages from the server. They can begin and end anywhere in records.
struct Messages<'a> {
    records: &'a mut Records,
    data: [u8; MAX_MESSAGES],
    /// Where the next message starts.
    start: usize,
    end: usize,
    /// The checksum of everything that both sides have said.
    hasher: Hasher,
    timeout: u64,
}

impl Messages<'_> {
    /// Waits for the next message, and returns its kind and where its content is.
    fn next(&mut self) -> Result<(u8, Range<usize>), Problem> {
        loop {
            let data = &self.data[self.start..self.end];
            if let Some((kind, content)) = split(data) {
                let end = self.start + 4 + content.len();
                self.hasher.add(&self.data[self.start..end]);
                let content = self.start + 4..end;
                self.start = end;
                return Ok((kind, content));
            }
            let (kind, length) = self.records.receive(self.timeout)?;
            match kind {
                HANDSHAKE => {
                    let space = self.data[self.end..].get_mut(..length);
                    let input = &self.records.input[HEADER..][..length];
                    space.ok_or(Problem::Broken)?.copy_from_slice(input);
                    self.end += length;
                }
                CHANGE => {}
                ALERT => return Err(self.records.read_alert(length)),
                _ => return Err(Problem::Broken),
            }
        }
    }

    fn expect(&mut self, wanted: u8) -> Result<Range<usize>, Problem> {
        let (kind, content) = self.next()?;
        (kind == wanted).then_some(content).ok_or(Problem::Broken)
    }

    fn digest(&self) -> Digest {
        self.hasher.clone().finish()
    }

    fn send(&mut self, message: &[u8]) -> Result<(), Problem> {
        self.hasher.add(message);
        self.records.send(HANDSHAKE, message)
    }

    /// The next message will have other keys, so nothing may be left.
    fn check_empty(&self) -> Result<(), Problem> {
        (self.start == self.end)
            .then_some(())
            .ok_or(Problem::Broken)
    }
}

fn next_secret(secret: &[u8], purpose: &str, context: &[u8]) -> Digest {
    let mut result = [0; 32];
    derive(secret, purpose, context, &mut result);
    Digest::new(&result)
}

pub fn run(records: &mut Records, host: &str, timeout: u64) -> Result<(), Problem> {
    if host.is_empty() || host.len() > 253 {
        return Err(Problem::OtherName);
    }
    // Without a clock, nobody can say whether a certificate is still valid.
    let now = crate::time()?;
    let mut secret = [0; 32];
    let mut random = [0; 64];
    crate::fill_with_random(&mut secret);
    crate::fill_with_random(&mut random);

    let mut messages = Messages {
        records,
        data: [0; MAX_MESSAGES],
        start: 0,
        end: 0,
        hasher: Hasher::new(Kind::Sha256),
        timeout,
    };
    let hello = write_hello(host, &random, &exchange(&secret, &exchange::BASE));
    messages.send(&hello.data[..hello.length])?;

    let answer = messages.expect(SERVER_HELLO)?;
    messages.check_empty()?;
    let (suite, point) = read_hello(&messages.data[answer], &random[32..])?;
    let shared = exchange(&secret, &point);
    if shared == [0; 32] {
        return Err(Problem::Broken);
    }

    // Each secret comes from the one before it, and from all messages until then.
    let nothing = Kind::Sha256.of(&[]);
    let early = sign(&[0; 32], &[&[0; 32]]);
    let main = sign(&next_secret(&early, "derived", &nothing), &[&shared]);
    let digest = messages.digest();
    let own_secret = next_secret(&main, "c hs traffic", &digest);
    let other_secret = next_secret(&main, "s hs traffic", &digest);
    messages.records.reading = Some(Keys::new(suite, other_secret));

    messages.expect(MORE)?;
    let (mut kind, mut chain) = messages.next()?;
    let mut request = None;
    if kind == REQUEST {
        request = Some(chain);
        (kind, chain) = messages.next()?;
    }
    if kind != CERTIFICATE {
        return Err(Problem::Broken);
    }
    let signed = messages.digest();
    let proof = messages.expect(PROOF)?;
    let before_end = messages.digest();
    let end = messages.expect(FINISHED)?;
    messages.check_empty()?;

    let expected = sign(&next_secret(&other_secret, "finished", &[]), &[&before_end]);
    if !super::aes::is_same(&messages.data[end], &expected) {
        return Err(Problem::Broken);
    }
    check_server(
        &messages.data[chain],
        &messages.data[proof],
        &signed,
        host,
        now,
    )?;

    let main = sign(&next_secret(&main, "derived", &nothing), &[&[0; 32]]);
    let digest = messages.digest();
    let reading = next_secret(&main, "s ap traffic", &digest);
    let writing = next_secret(&main, "c ap traffic", &digest);

    // Some devices on the way only let it through if it looks like TLS 1.2.
    messages.records.send(CHANGE, &[1])?;
    messages.records.writing = Some(Keys::new(suite, own_secret));
    if let Some(request) = request {
        // We have no certificate, and say so.
        let context = Reader(&messages.data[request]).sized(1);
        let mut answer = Writer {
            data: [0; 768],
            length: 0,
        };
        answer.add(&[CERTIFICATE]);
        let context = context.ok_or(Problem::Broken)?;
        answer.add_sized(3, |answer| {
            answer.add_sized(1, |answer| answer.add(context));
            answer.add(&[0; 3]);
        });
        messages.send(&answer.data[..answer.length])?;
    }
    let mut message = [0; 36];
    message[..4].copy_from_slice(&[FINISHED, 0, 0, 32]);
    let digest = messages.digest();
    let code = sign(&next_secret(&own_secret, "finished", &[]), &[&digest]);
    message[4..].copy_from_slice(&code);
    messages.send(&message)?;

    messages.records.reading = Some(Keys::new(suite, reading));
    messages.records.writing = Some(Keys::new(suite, writing));
    Ok(())
}

/// Says what we know, and starts to agree on a secret.
fn write_hello(host: &str, random: &[u8; 64], point: &[u8; 32]) -> Writer {
    let mut hello = Writer {
        data: [0; 768],
        length: 0,
    };
    hello.add(&[CLIENT_HELLO]);
    hello.add_sized(3, |hello| {
        // The real version comes further below.
        hello.add(&[3, 3]);
        hello.add(&random[..32]);
        hello.add_sized(1, |hello| hello.add(&random[32..]));
        // The ciphers, with the faster one first, and no compression.
        hello.add(&[0, 4, 0x13, 0x03, 0x13, 0x01, 1, 0]);
        hello.add_sized(2, |hello| {
            // Addresses have no place here.
            if host.parse::<Ipv4Addr>().is_err() {
                hello.add_extension(0, |hello| {
                    hello.add_sized(2, |hello| {
                        hello.add(&[0]);
                        let host = host.strip_suffix('.').unwrap_or(host);
                        hello.add_sized(2, |hello| hello.add(host.as_bytes()));
                    });
                });
            }
            hello.add_extension(10, |hello| {
                hello.add_sized(2, |hello| hello.add(&EXCHANGE));
            });
            // The ways to sign that `read_method` knows, and some that are only
            // for certificates.
            hello.add_extension(13, |hello| {
                hello.add_sized(2, |hello| {
                    hello.add(&[4, 3, 5, 3, 8, 4, 8, 5, 8, 6, 4, 1, 5, 1, 6, 1]);
                });
            });
            hello.add_extension(43, |hello| {
                hello.add_sized(1, |hello| hello.add(&TLS_1_3));
            });
            hello.add_extension(51, |hello| {
                hello.add_sized(2, |hello| {
                    hello.add(&EXCHANGE);
                    hello.add_sized(2, |hello| hello.add(point));
                });
            });
        });
    });
    hello
}

/// Finds the cipher and the point that the server has chosen.
fn read_hello(data: &[u8], id: &[u8]) -> Result<(Suite, [u8; 32]), Problem> {
    let mut hello = Reader(data);
    let (own_id, suite, extensions) = (|| {
        hello.take(2 + 32)?;
        let id = hello.sized(1)?;
        let suite = hello.take(2)?;
        let is_plain = hello.take(1)? == [0];
        let extensions = if hello.0.is_empty() {
            &[]
        } else {
            hello.sized(2)?
        };
        (is_plain && hello.0.is_empty()).then_some((id, suite, extensions))
    })()
    .ok_or(Problem::Broken)?;

    let (mut version, mut share) = (None, None);
    let mut extensions = Reader(extensions);
    while !extensions.0.is_empty() {
        let number = extensions.take(2).ok_or(Problem::Broken)?;
        let content = extensions.sized(2).ok_or(Problem::Broken)?;
        match number {
            [0, 43] => version = Some(content),
            [0, 51] => share = Some(content),
            _ => return Err(Problem::Broken),
        }
    }
    // Servers that want another way to agree on a secret send no point.
    let point = share.and_then(|share| {
        let mut share = Reader(share);
        (share.take(2)? == EXCHANGE).then_some(())?;
        share.sized(2)?.try_into().ok()
    });
    let (Some(point), true) = (point, version == Some(&TLS_1_3)) else {
        return Err(Problem::Unknown);
    };
    if own_id != id {
        return Err(Problem::Broken);
    }
    match suite {
        [0x13, 0x01] => Ok((Suite::Aes, point)),
        [0x13, 0x03] => Ok((Suite::ChaCha, point)),
        _ => Err(Problem::Broken),
    }
}

/// Checks the certificates, and that the server has the key of the first one.
fn check_server(
    chain: &[u8],
    proof: &[u8],
    signed: &[u8],
    host: &str,
    now: u64,
) -> Result<(), Problem> {
    let mut certificates: [&[u8]; MAX_CHAIN] = [&[]; MAX_CHAIN];
    let mut count = 0;
    let mut chain = Reader(chain);
    let is_plain = chain.sized(1) == Some(&[]);
    let mut list = Reader(chain.sized(3).ok_or(Problem::Broken)?);
    if !is_plain || !chain.0.is_empty() {
        return Err(Problem::Broken);
    }
    while !list.0.is_empty() {
        let certificate = list.sized(3).ok_or(Problem::Broken)?;
        list.sized(2).ok_or(Problem::Broken)?;
        // What is too much cannot be necessary.
        if let Some(place) = certificates.get_mut(count) {
            *place = certificate;
            count += 1;
        }
    }

    let own = certificate::verify(&certificates[..count], host, now)?;
    let mut proof = Reader(proof);
    let method = proof.take(2).and_then(read_method).ok_or(Problem::Broken)?;
    let signature = proof.sized(2).ok_or(Problem::Broken)?;
    let start = [b' '; 64];
    let name = b"TLS 1.3, server CertificateVerify\0";
    let is_right = own
        .key
        .has_signed(method, &[&start, name, signed], signature);
    is_right.then_some(()).ok_or(Problem::Broken)
}

fn read_method(number: &[u8]) -> Option<Method> {
    match number {
        [4, 3] => Some(Method::Ecdsa(Kind::Sha256)),
        [5, 3] => Some(Method::Ecdsa(Kind::Sha384)),
        [8, 4] => Some(Method::Pss(Kind::Sha256)),
        [8, 5] => Some(Method::Pss(Kind::Sha384)),
        [8, 6] => Some(Method::Pss(Kind::Sha512)),
        _ => None,
    }
}

//! Secure connections, as in "https". Nobody on the way can read or change what
//! goes through them, and the server has to prove that it has the right name.
//!
//! This is TLS 1.3 (RFC 8446) and nothing older. It does not find out whether
//! someone has taken a certificate back before its time was over.

#[path = "../../../src/util/aes.rs"]
mod aes;
pub mod blake;
pub mod boxes;
mod certificate;
pub mod cipher;
#[expect(dead_code, reason = "the kernel needs more of it")]
#[path = "../../../src/util/calendar.rs"]
mod days;
mod der;
pub mod exchange;
mod handshake;
pub mod hash;
mod modulus;
mod signature;
mod test;

pub use test::self_test;

use crate::{Error, network};
use cipher::{CODE_SIZE, Cipher};
use core::fmt;
use hash::{Digest, derive};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The connection below this one does not work.
    Connection(Error),
    /// It ended without saying so, which could be someone's fault on the way.
    Cut,
    /// The server does not want to go on, for the reason with this number.
    Refused(u8),
    /// The server only knows older or other ways.
    Unknown,
    /// Something came that makes no sense, or that someone has changed.
    Broken,
    /// The certificate makes no sense or needs something that we do not know.
    UnknownCertificate,
    /// The certificate is for another server.
    OtherName,
    /// The certificate is too old or too new, or the clock is wrong.
    WrongTime,
    /// Nobody that we trust vouches for the server.
    Untrusted,
}

impl Problem {
    pub fn message(self) -> &'static str {
        match self {
            Self::Connection(error) => error.message(),
            Self::Cut => "the connection ended too early",
            Self::Refused(_) => "the server refused, maybe because it only knows older ways",
            Self::Unknown => "the server does not know TLS 1.3 or our way to use it",
            Self::Broken => "something is wrong with what the server sent",
            Self::UnknownCertificate => "the certificate of the server makes no sense",
            Self::OtherName => "the certificate is for another server",
            Self::WrongTime => "the certificate is not valid now, or the clock is wrong",
            Self::Untrusted => "nobody we trust vouches for the server",
        }
    }
}

impl From<Error> for Problem {
    fn from(error: Error) -> Self {
        Self::Connection(error)
    }
}

/// What a record has in it.
const CHANGE: u8 = 20;
const ALERT: u8 = 21;
const HANDSHAKE: u8 = 22;
const DATA: u8 = 23;

const HEADER: usize = 5;
/// The most data in a record.
const MAX_DATA: usize = 1 << 14;
const MAX_RECORD: usize = HEADER + MAX_DATA + 256;
/// We send smaller ones, which need less space.
const MAX_SENT: usize = 4096;

/// Messages that can come at any time.
const NEW_TICKET: u8 = 4;
const NEW_KEY: u8 = 24;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Suite {
    Aes,
    ChaCha,
}

/// The key for one direction.
struct Keys {
    suite: Suite,
    secret: Digest,
    cipher: Cipher,
    start: [u8; 12],
    /// How many records there were with this key.
    count: u64,
}

impl Keys {
    fn new(suite: Suite, secret: Digest) -> Self {
        let mut start = [0; 12];
        derive(&secret, "iv", &[], &mut start);
        let cipher = match suite {
            Suite::ChaCha => {
                let mut key = [0; 32];
                derive(&secret, "key", &[], &mut key);
                Cipher::cha_cha(&key)
            }
            Suite::Aes => {
                let mut key = [0; 16];
                derive(&secret, "key", &[], &mut key);
                Cipher::aes(&key)
            }
        };
        Self {
            suite,
            secret,
            cipher,
            start,
            count: 0,
        }
    }

    /// The key that comes after this one.
    fn next(&self) -> Self {
        let mut secret = [0; 32];
        derive(&self.secret, "traffic upd", &[], &mut secret);
        Self::new(self.suite, Digest::new(&secret))
    }

    /// A number that is different for each record.
    fn number(&mut self) -> [u8; 12] {
        let mut number = self.start;
        for (byte, count) in number[4..].iter_mut().zip(self.count.to_be_bytes()) {
            *byte ^= count;
        }
        self.count += 1;
        number
    }
}

/// Sends and receives records, which are encrypted as soon as there are keys.
struct Records {
    connection: network::Connection,
    reading: Option<Keys>,
    writing: Option<Keys>,
    input: [u8; MAX_RECORD],
    /// How much of the next record is there already.
    filled: usize,
}

impl Records {
    /// Waits for the next record. Returns its kind, and how much of `input` it
    /// uses after the header. If the time is over, trying again goes on with it.
    fn receive(&mut self, timeout: u64) -> Result<(u8, usize), Problem> {
        self.fill(HEADER, timeout)?;
        let [kind, _, _, length @ ..] = *self.input.first_chunk::<HEADER>().unwrap();
        let length = usize::from(u16::from_be_bytes(length));
        if length == 0 || length > MAX_RECORD - HEADER {
            return Err(Problem::Broken);
        }
        self.fill(HEADER + length, timeout)?;
        self.filled = 0;
        // Nobody encrypts this one, because it means nothing any more.
        let Some(keys) = self.reading.as_mut().filter(|_| kind != CHANGE) else {
            return Ok((kind, length));
        };
        let size = length.checked_sub(CODE_SIZE).ok_or(Problem::Broken)?;
        let (header, rest) = self.input.split_at_mut(HEADER);
        let (data, code) = rest[..length].split_at_mut(size);
        let number = keys.number();
        if kind != DATA || !keys.cipher.open(&number, header, data, code) {
            return Err(Problem::Broken);
        }
        // The kind is the last byte that is not zero.
        let end = data.iter().rposition(|&byte| byte != 0);
        let end = end.ok_or(Problem::Broken)?;
        if end > MAX_DATA {
            return Err(Problem::Broken);
        }
        Ok((data[end], end))
    }

    fn fill(&mut self, end: usize, timeout: u64) -> Result<(), Problem> {
        while self.filled < end {
            let rest = &mut self.input[self.filled..end];
            match self.connection.receive(rest, timeout)? {
                0 => return Err(Problem::Cut),
                count => self.filled += count,
            }
        }
        Ok(())
    }

    /// What a record says that is not for us to read as data.
    fn read_alert(&self, length: usize) -> Problem {
        match self.input[HEADER..HEADER + length] {
            [_, reason] => Problem::Refused(reason),
            _ => Problem::Broken,
        }
    }

    fn send(&mut self, kind: u8, data: &[u8]) -> Result<(), Problem> {
        for part in data.chunks(MAX_SENT) {
            let mut record = [0; HEADER + MAX_SENT + 1 + CODE_SIZE];
            let (header, rest) = record.split_at_mut(HEADER);
            rest[..part.len()].copy_from_slice(part);
            let mut size = part.len();
            if let Some(keys) = &mut self.writing {
                rest[size] = kind;
                size += 1;
                let length = ((size + CODE_SIZE) as u16).to_be_bytes();
                header.copy_from_slice(&[DATA, 3, 3, length[0], length[1]]);
                let number = keys.number();
                let code = keys.cipher.seal(&number, header, &mut rest[..size]);
                rest[size..][..CODE_SIZE].copy_from_slice(&code);
                size += CODE_SIZE;
            } else {
                let length = (size as u16).to_be_bytes();
                header.copy_from_slice(&[kind, 3, 3, length[0], length[1]]);
            }
            self.connection.send(&record[..HEADER + size])?;
        }
        Ok(())
    }
}

/// A connection that nobody else can read. It needs about 17 KiB.
pub struct Connection {
    records: Records,
    /// The part of the input that nobody has read yet.
    start: usize,
    end: usize,
    is_over: bool,
    /// The start of a message that is not data.
    message: [u8; 5],
    message_length: usize,
    /// How much of a ticket is still to come.
    to_skip: u32,
}

impl Connection {
    /// Makes an ordinary connection secure. `host` is the name that the server
    /// has to prove, or its address. The longest time to wait for each answer is
    /// in milliseconds.
    pub fn new(connection: network::Connection, host: &str, timeout: u64) -> Result<Self, Problem> {
        let mut records = Records {
            connection,
            reading: None,
            writing: None,
            input: [0; MAX_RECORD],
            filled: 0,
        };
        if let Err(problem) = handshake::run(&mut records, host, timeout) {
            // Says why, unless it was the server who ended it.
            let reason = match problem {
                Problem::Connection(_) | Problem::Cut | Problem::Refused(_) => return Err(problem),
                Problem::Unknown => 40,
                Problem::Broken => 50,
                Problem::UnknownCertificate | Problem::OtherName => 42,
                Problem::WrongTime => 45,
                Problem::Untrusted => 48,
            };
            let _ = records.send(ALERT, &[2, reason]);
            return Err(problem);
        }
        Ok(Self {
            records,
            start: 0,
            end: 0,
            is_over: false,
            message: [0; 5],
            message_length: 0,
            to_skip: 0,
        })
    }

    /// For `Wait::any`, to find out when there may be more data. There can also be
    /// some here already, so ask for all of it before.
    pub fn input(&self) -> crate::screen::Wait<'_> {
        self.records.connection.input()
    }

    /// Waits for data. Returns its length, or zero after the end.
    pub fn receive(&mut self, buffer: &mut [u8], timeout: u64) -> Result<usize, Problem> {
        while self.start == self.end {
            if self.is_over || buffer.is_empty() {
                return Ok(0);
            }
            let (kind, length) = self.records.receive(timeout)?;
            match kind {
                DATA => {
                    self.start = HEADER;
                    self.end = HEADER + length;
                }
                // The usual end.
                ALERT if self.records.input[HEADER..HEADER + length] == [1, 0] => {
                    self.is_over = true;
                }
                ALERT => return Err(self.records.read_alert(length)),
                HANDSHAKE => self.handle_messages(length)?,
                _ => return Err(Problem::Broken),
            }
        }
        let data = &self.records.input[self.start..self.end];
        let count = data.len().min(buffer.len());
        buffer[..count].copy_from_slice(&data[..count]);
        self.start += count;
        Ok(count)
    }

    /// Servers send these after the start, and can spread them over several
    /// records. The tickets would make the next connection faster, but we do not
    /// keep them.
    fn handle_messages(&mut self, length: usize) -> Result<(), Problem> {
        for place in HEADER..HEADER + length {
            if self.to_skip > 0 {
                self.to_skip -= 1;
                continue;
            }
            self.message[self.message_length] = self.records.input[place];
            self.message_length += 1;
            match self.message[..self.message_length] {
                [NEW_TICKET, a, b, c] => {
                    self.to_skip = u32::from_be_bytes([0, a, b, c]);
                    self.message_length = 0;
                }
                [NEW_KEY, 0, 0, 1] | [_] | [_, _] | [_, _, _] => {}
                // The next record has the new key already.
                [_, _, _, _, wants_ours @ 0..=1] if place + 1 == HEADER + length => {
                    self.message_length = 0;
                    self.change_keys(wants_ours == 1)?;
                }
                _ => return Err(Problem::Broken),
            }
        }
        Ok(())
    }

    fn change_keys(&mut self, both: bool) -> Result<(), Problem> {
        let keys = self.records.reading.as_mut().ok_or(Problem::Broken)?;
        *keys = keys.next();
        if both {
            self.records.send(HANDSHAKE, &[NEW_KEY, 0, 0, 1, 0])?;
            let keys = self.records.writing.as_mut().ok_or(Problem::Broken)?;
            *keys = keys.next();
        }
        Ok(())
    }

    pub fn send(&mut self, data: &[u8]) -> Result<(), Problem> {
        self.records.send(DATA, data)
    }
}

impl fmt::Write for Connection {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.send(text.as_bytes()).map_err(|_| fmt::Error)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        // So that the server knows that nothing is missing.
        let _ = self.records.send(ALERT, &[1, 0]);
    }
}

//! The connection to the control server, which has its own encryption inside of
//! whatever is around it. That way, nobody between can change what it says.

use crate::server::json::Json;
use crate::server::stream::{Problem, Server, Stream};
use crate::tunnel::noise::{Digits, Key, Noise, Pair, parse_key};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use uno::screen::Wait;
use uno::tls::cipher::{CODE_SIZE, Cipher};

/// Which version of Tailscale we understand. The server adjusts to that.
pub const VERSION: u16 = 113;

const NAME: &str = "Noise_IK_25519_ChaChaPoly_BLAKE2s";
const START: u8 = 1;
const ANSWER: u8 = 2;
const PROBLEM: u8 = 3;
const RECORD: u8 = 4;
const HEADER: usize = 3;
const MAX_RECORD: usize = 4096;

pub struct ControlStream {
    stream: Stream,
    sending: Cipher,
    receiving: Cipher,
    sent: u64,
    received: u64,
    /// What came in and is not a whole record yet.
    input: Vec<u8>,
}

/// The key of the server, which proves that it is the right one from then on. Only a
/// secure connection can tell which one that is.
pub fn ask_for_key(server: &Server) -> Result<Key, Problem> {
    let mut stream = server.connect(None)?;
    let host = &server.host;
    stream.send(
        format!("GET /key?v={VERSION} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n")
            .as_bytes(),
    )?;
    let mut answer = Vec::new();
    while answer.len() < 64 * 1024 && matches!(stream.receive(&mut answer, 10_000), Ok(1..)) {}
    // What comes before the object is of no interest.
    let start = answer.iter().position(|&byte| byte == b'{');
    let end = answer.iter().rposition(|&byte| byte == b'}');
    let answer = start
        .zip(end)
        .and_then(|(start, end)| answer.get(start..=end));
    let answer = answer.and_then(Json::parse).unwrap_or_default();
    parse_key(answer.get("publicKey").text(), "mkey:")
        .ok_or_else(|| format!("{host} is no control server"))
}

/// The numbers for records count up, and have their highest byte first.
fn number(count: &mut u64) -> [u8; 12] {
    let mut number = [0; 12];
    number[4..].copy_from_slice(&count.to_be_bytes());
    *count += 1;
    number
}

fn start(machine: &Pair, server: &Key, own: &Pair) -> Option<(Noise, Vec<u8>)> {
    let about = format!("Tailscale Control Protocol v{VERSION}");
    let mut noise = Noise::new(NAME, about.as_bytes(), server);
    let mut message = Vec::new();
    message.extend_from_slice(&VERSION.to_be_bytes());
    message.extend_from_slice(&[START, 0, 96]);
    message.extend_from_slice(&own.public);
    noise.add(&own.public);
    let cipher = noise.mix_keys(&own.secret, server)?;
    message.extend_from_slice(&noise.seal(&cipher, &machine.public));
    let cipher = noise.mix_keys(&machine.secret, server)?;
    message.extend_from_slice(&noise.seal(&cipher, &[]));
    Some((noise, message))
}

fn finish(mut noise: Noise, machine: &Pair, own: &Pair, answer: &[u8]) -> Option<[Cipher; 2]> {
    let (other, proof) = answer.split_first_chunk::<32>()?;
    noise.add(other);
    noise.mix_keys(&own.secret, other)?;
    let cipher = noise.mix_keys(&machine.secret, other)?;
    noise.open(&cipher, proof)?;
    Some(noise.finish())
}

impl ControlStream {
    pub fn new(server: &Server, key: &Key, machine: &Pair) -> Result<Self, Problem> {
        let own = Pair::new();
        let (noise, message) =
            start(machine, key, &own).ok_or("the key of the server makes no sense")?;
        let mut stream = server.connect(None)?;
        let mut input = stream.upgrade(&format!(
            "POST /ts2021 HTTP/1.1\r\nHost: {}\r\nUpgrade: tailscale-control-protocol\r\n\
             Connection: upgrade\r\nX-Tailscale-Handshake: {}\r\nContent-Length: 0\r\n\r\n",
            server.host,
            Base64(&message)
        ))?;
        let content = loop {
            if let Some((kind, content)) = split(&input) {
                let content = content.to_vec();
                input.drain(..HEADER + content.len());
                match kind {
                    ANSWER => break content,
                    PROBLEM => return Err(String::from_utf8_lossy(&content).into()),
                    _ => return Err("the server gives a strange answer".into()),
                }
            }
            if stream.receive(&mut input, 10_000)? == 0 {
                return Err("the server does not answer".into());
            }
        };
        let ciphers = finish(noise, machine, &own, &content);
        let [sending, receiving] = ciphers.ok_or("the server is not the one that it says it is")?;
        Ok(Self {
            stream,
            sending,
            receiving,
            sent: 0,
            received: 0,
            input,
        })
    }

    /// Adds what comes in to `data`, like `Stream::receive`.
    pub fn receive(&mut self, data: &mut Vec<u8>, timeout: u64) -> Result<usize, Problem> {
        let before = data.len();
        let mut timeout = timeout;
        loop {
            while let Some((kind, content)) = split(&self.input) {
                let length = content.len();
                let size = length.checked_sub(CODE_SIZE);
                let size = size.filter(|_| kind == RECORD).ok_or("damaged data")?;
                let (content, code) = self.input[HEADER..][..length].split_at_mut(size);
                let number = number(&mut self.received);
                if !self.receiving.open(&number, &[], content, code) {
                    return Err("damaged data".into());
                }
                data.extend_from_slice(content);
                self.input.drain(..HEADER + length);
                // Whoever has something does not have to wait for more.
                timeout = 0;
            }
            if self.stream.receive(&mut self.input, timeout)? == 0 {
                return Ok(data.len() - before);
            }
        }
    }

    pub fn send(&mut self, data: &[u8]) -> Result<(), Problem> {
        for part in data.chunks(MAX_RECORD - HEADER - CODE_SIZE) {
            let length = ((part.len() + CODE_SIZE) as u16).to_be_bytes();
            let mut record = Vec::with_capacity(MAX_RECORD);
            record.extend_from_slice(&[RECORD, length[0], length[1]]);
            record.extend_from_slice(part);
            let number = number(&mut self.sent);
            let code = self.sending.seal(&number, &[], &mut record[HEADER..]);
            record.extend_from_slice(&code);
            self.stream.send(&record)?;
        }
        Ok(())
    }

    pub fn input(&self) -> Wait<'_> {
        self.stream.input()
    }
}

/// The kind of the first record and what is in it, if all of it is there.
fn split(input: &[u8]) -> Option<(u8, &[u8])> {
    let (&[kind, high, low], rest) = input.split_first_chunk::<HEADER>()?;
    let length = usize::from(u16::from_be_bytes([high, low]));
    Some((kind, rest.get(..length)?))
}

/// Shows bytes with letters, digits and a few signs.
struct Base64<'a>(&'a [u8]);

impl core::fmt::Display for Base64<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        const SIGNS: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        for part in self.0.chunks(3) {
            let mut bytes = [0; 4];
            bytes[1..][..part.len()].copy_from_slice(part);
            let bits = u32::from_be_bytes(bytes);
            for i in 0..4 {
                let sign = SIGNS[(bits >> (18 - 6 * i) & 63) as usize];
                let sign = if i > part.len() { b'=' } else { sign };
                write!(f, "{}", char::from(sign))?;
            }
        }
        Ok(())
    }
}

pub fn self_test() {
    for (data, expected) in [("", ""), ("a", "YQ=="), ("ab", "YWI="), ("abc", "YWJj")] {
        assert_eq!(format!("{}", Base64(data.as_bytes())), expected);
    }
    let key = [0xA5; 32];
    let text = format!("mkey:{}", Digits(&key));
    assert_eq!(parse_key(&text, "mkey:"), Some(key));
    assert_eq!(parse_key(&text, "nodekey:"), None);
    assert_eq!(parse_key("mkey:a5", "mkey:"), None);
}

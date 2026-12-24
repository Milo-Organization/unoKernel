//! Finds out the address that belongs to a name, with the protocol DNS.

use super::packet::{address_at, u16_at, u32_at};
use crate::abi::Error;
use crate::util::sync::SpinLock;
use core::net::Ipv4Addr;

pub const PORT: u16 = 53;
pub const MAX_NAME: usize = 253;

/// Asks for IPv4 addresses, on the internet.
const QUESTION: [u8; 4] = [0, 1, 0, 1];
const HEADER: usize = 12;

pub struct Question {
    bytes: [u8; HEADER + MAX_NAME + 2 + 4],
    length: usize,
}

impl Question {
    /// Returns nothing if the name cannot exist.
    pub fn new(name: &str) -> Option<Self> {
        let name = name.strip_suffix('.').unwrap_or(name);
        if name.is_empty() || name.len() > MAX_NAME {
            return None;
        }
        let mut question = Self {
            bytes: [0; _],
            length: 0,
        };
        // One question, and the server should ask others if it has to.
        question.add(&[0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
        for part in name.split('.') {
            let is_allowed = |c: u8| c.is_ascii_alphanumeric() || c == b'-' || c == b'_';
            if !(1..=63).contains(&part.len()) || !part.bytes().all(is_allowed) {
                return None;
            }
            question.add(&[part.len() as u8]);
            question.add(part.as_bytes());
        }
        question.add(&[0]);
        question.add(&QUESTION);
        Some(question)
    }

    /// Answers will have the same number.
    pub fn set_number(&mut self, number: u16) {
        self.bytes[..2].copy_from_slice(&number.to_be_bytes());
    }

    fn add(&mut self, data: &[u8]) {
        self.bytes[self.length..][..data.len()].copy_from_slice(data);
        self.length += data.len();
    }

    fn has_same_name(&self, other: &Self) -> bool {
        self.as_slice()[HEADER..].eq_ignore_ascii_case(&other.as_slice()[HEADER..])
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

/// Returns where a name ends that starts at the offset.
fn skip_name(data: &[u8], mut offset: usize) -> Option<usize> {
    loop {
        match *data.get(offset)? {
            0 => return Some(offset + 1),
            // The rest of the name is somewhere else.
            0xC0.. => return Some(offset + 2),
            length => offset += 1 + usize::from(length),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub address: Ipv4Addr,
    /// How long it stays right, in seconds.
    pub time: u32,
}

/// Answers from before. Asking again would only take time.
pub struct Cache([Option<Known>; 32]);

struct Known {
    question: Question,
    address: Ipv4Addr,
    until: u64,
}

impl Cache {
    pub const EMPTY: Self = Self([const { None }; 32]);

    pub fn find(&self, question: &Question, now: u64) -> Option<Ipv4Addr> {
        self.0
            .iter()
            .flatten()
            .find(|known| now < known.until && known.question.has_same_name(question))
            .map(|known| known.address)
    }

    /// Remembers an answer instead of the one that is too old first.
    pub fn add(&mut self, question: Question, answer: Answer, now: u64) {
        const LONGEST: u32 = 24 * 60 * 60;
        let places = self.0.iter_mut();
        let place = places.min_by_key(|place| match place {
            Some(known) if known.question.has_same_name(&question) => 0,
            Some(known) => known.until.max(1),
            None => 1,
        });
        *place.expect("there are places") = Some(Known {
            question,
            address: answer.address,
            until: now + u64::from(answer.time.min(LONGEST)) * 1000,
        });
    }
}

/// Reads an answer. Returns nothing if it is not for this question.
pub fn parse(data: &[u8], question: &[u8]) -> Option<Result<Answer, Error>> {
    const IS_ANSWER: u8 = 0x80;
    const NO_SUCH_NAME: u8 = 3;

    let (asked, answered) = (question.get(HEADER..)?, data.get(HEADER..)?);
    let is_ours = data[..2] == question[..2]
        && data[2] & IS_ANSWER != 0
        && answered.get(..asked.len())?.eq_ignore_ascii_case(asked);
    if !is_ours {
        return None;
    }
    match data[3] & 0xF {
        0 => {}
        NO_SUCH_NAME => return Some(Err(Error::NotFound)),
        _ => return Some(Err(Error::DeviceFailed)),
    }
    let mut offset = question.len();
    let mut time = u32::MAX;
    for _ in 0..u16_at(data, 6)? {
        offset = skip_name(data, offset)?;
        let length = usize::from(u16_at(data, offset + 8)?);
        time = time.min(u32_at(data, offset + 4)?);
        // Other answers say what the name is short for, and come before this.
        if data.get(offset..offset + 4)? == QUESTION && length == 4 {
            return Some(Ok(Answer {
                address: address_at(data, offset + 10)?,
                time,
            }));
        }
        offset += 10 + length;
    }
    Some(Err(Error::NotFound))
}

pub fn self_test() {
    const TOO_LONG: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
    for name in ["", ".", "a..b", "a b", "ä.de", TOO_LONG] {
        assert!(Question::new(name).is_none(), "{name}");
    }
    let mut question = Question::new("Ab.example.").expect("it is fine");
    question.set_number(0x1234);
    let question = question.as_slice();
    assert_eq!(&question[12..25], b"\x02Ab\x07example\x00\x00");
    let mut data = [0; 100];
    data[..question.len()].copy_from_slice(question);
    data[2] = 0x81;
    data[7] = 2;
    let answers = [
        0xC0, 12, 0, 5, 0, 1, 0, 0, 0, 9, 0, 2, 0xC0, 12, // short for itself
        0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 9, 0, 4, 1, 2, 3, 4,
    ];
    let end = question.len() + answers.len();
    data[question.len()..end].copy_from_slice(&answers);
    let address = Ipv4Addr::new(1, 2, 3, 4);
    let answer = Answer { address, time: 9 };
    assert_eq!(parse(&data[..end], question), Some(Ok(answer)));
    for length in 0..end {
        assert_eq!(parse(&data[..length], question), None, "{length}");
    }
    data[3] = 3;
    let missing = Some(Err(Error::NotFound));
    assert_eq!(parse(&data[..end], question), missing);
    data[0] = 0;
    assert_eq!(parse(&data[..end], question), None);

    // This is too big for a stack.
    static CACHE: SpinLock<Cache> = SpinLock::new(Cache::EMPTY);
    let mut cache = CACHE.lock();
    let ask = |name: &str| Question::new(name).expect("it is fine");
    let answer = Answer { address, time: 5 };
    cache.add(ask("a.example"), answer, 1000);
    cache.add(ask("b.example"), Answer { time: 9, ..answer }, 1000);
    assert_eq!(cache.find(&ask("A.Example"), 5999), Some(address));
    assert_eq!(cache.find(&ask("a.example"), 6000), None);
    assert_eq!(cache.find(&ask("example"), 1000), None);
    for i in 0..31 {
        let name = [b'c', b'a' + i % 26, b'a' + i / 26];
        let name = str::from_utf8(&name).expect("it is ASCII");
        let question = Question::new(name).expect("it is fine");
        cache.add(question, Answer { time: 60, ..answer }, 2000);
    }
    // The one that was the first to become too old is gone.
    assert_eq!(cache.find(&ask("a.example"), 2000), None);
    assert_eq!(cache.find(&ask("b.example"), 2000), Some(address));
}

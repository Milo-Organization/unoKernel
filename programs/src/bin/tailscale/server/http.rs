//! A small client for HTTP/2, with several requests at once over the connection to
//! the control server. That one only talks this version.

use crate::server::control_stream::ControlStream;
use crate::server::stream::Problem;
use alloc::format;
use alloc::vec::Vec;
use uno::screen::Wait;

const HELLO: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
const HEADER: usize = 9;
const MAX_FRAME: usize = 16 * 1024;
/// How much the server may send before we say that there is more room.
const ROOM: u32 = 1 << 24;
/// The most that we keep for one answer.
const MAX_ANSWER: usize = 32 << 20;

// What a frame has in it.
const DATA: u8 = 0;
const HEADERS: u8 = 1;
const RESET: u8 = 3;
const SETTINGS: u8 = 4;
const PING: u8 = 6;
const GO_AWAY: u8 = 7;
const MORE_ROOM: u8 = 8;
const MORE_HEADERS: u8 = 9;

// Flags of frames.
const IS_LAST: u8 = 1;
const IS_ANSWER: u8 = 1;
const ENDS_HEADERS: u8 = 4;
const IS_PADDED: u8 = 8;
const HAS_PRIORITY: u8 = 0x20;

/// The answer to one request, as far as it is there.
#[derive(Default)]
struct Answer {
    request: u32,
    /// Zero until there is one.
    status: u16,
    data: Vec<u8>,
    is_over: bool,
}

pub struct Http {
    stream: ControlStream,
    input: Vec<u8>,
    answers: Vec<Answer>,
    last_request: u32,
    /// What has come in since we last said how much room there is.
    received: u32,
    /// Has the server said nothing yet?
    is_new: bool,
}

impl Http {
    pub fn new(mut stream: ControlStream) -> Result<Self, Problem> {
        stream.send(HELLO)?;
        let mut http = Self {
            stream,
            input: Vec::new(),
            answers: Vec::new(),
            last_request: 0,
            received: 0,
            is_new: true,
        };
        let mut settings = Vec::new();
        // No memory for headers, no pushed answers, and how much room each answer has.
        for (number, value) in [(1u16, 0), (2, 0), (4, ROOM)] {
            settings.extend_from_slice(&number.to_be_bytes());
            settings.extend_from_slice(&value.to_be_bytes());
        }
        http.send(SETTINGS, 0, 0, &settings)?;
        http.send(MORE_ROOM, 0, 0, &ROOM.to_be_bytes())?;
        Ok(http)
    }

    fn send(&mut self, kind: u8, flags: u8, request: u32, content: &[u8]) -> Result<(), Problem> {
        let mut frame = Vec::with_capacity(HEADER + content.len());
        frame.extend_from_slice(&(content.len() as u32).to_be_bytes()[1..]);
        frame.extend_from_slice(&[kind, flags]);
        frame.extend_from_slice(&request.to_be_bytes());
        frame.extend_from_slice(content);
        self.stream.send(&frame)
    }

    /// Sends a request with JSON in it, and returns its number.
    pub fn post(&mut self, host: &str, path: &str, body: &str) -> Result<u32, Problem> {
        self.last_request += if self.last_request == 0 { 1 } else { 2 };
        let request = self.last_request;
        let length = format!("{}", body.len());
        let mut headers = Vec::new();
        for (name, value) in [
            (":method", "POST"),
            (":scheme", "https"),
            (":authority", host),
            (":path", path),
            ("content-type", "application/json"),
            ("content-length", &length),
        ] {
            // Written out, and not worth remembering.
            headers.push(0);
            for text in [name, value] {
                add_length(&mut headers, text.len());
                headers.extend_from_slice(text.as_bytes());
            }
        }
        self.send(HEADERS, ENDS_HEADERS, request, &headers)?;
        let mut parts = body.as_bytes().chunks(MAX_FRAME).peekable();
        while let Some(part) = parts.next() {
            let flags = if parts.peek().is_none() { IS_LAST } else { 0 };
            self.send(DATA, flags, request, part)?;
        }
        self.answers.push(Answer {
            request,
            ..Answer::default()
        });
        Ok(request)
    }

    /// Reads what is there. Returns whether there was anything.
    pub fn update(&mut self) -> Result<bool, Problem> {
        let count = self.stream.receive(&mut self.input, 0)?;
        self.read_frames()?;
        Ok(count > 0)
    }

    /// Some servers say something else before the first frame, which starts like a
    /// frame that would be too big. Nothing in there is of use for us.
    fn skip_start(&mut self) -> bool {
        const START: &[u8] = b"\xFF\xFF\xFFTS";

        let Some(header) = self.input.first_chunk::<HEADER>() else {
            return false;
        };
        if let Some(length) = header.strip_prefix(START) {
            let length = length.first_chunk().map_or(0, |&l| u32::from_be_bytes(l));
            let end = HEADER + length as usize;
            if self.input.len() < end {
                return false;
            }
            self.input.drain(..end);
        }
        self.is_new = false;
        true
    }

    fn read_frames(&mut self) -> Result<(), Problem> {
        if self.is_new && !self.skip_start() {
            return Ok(());
        }
        let mut start = 0;
        while let Some(header) = self.input[start..].first_chunk::<HEADER>() {
            let [a, b, c, kind, flags, id @ ..] = *header;
            let length = u32::from_be_bytes([0, a, b, c]) as usize;
            if length > MAX_FRAME {
                return Err("the server sends too much at once".into());
            }
            let Some(content) = self.input[start + HEADER..].get(..length) else {
                break;
            };
            let content = content.to_vec();
            start += HEADER + length;
            self.handle(kind, flags, u32::from_be_bytes(id) & !(1 << 31), &content)?;
        }
        self.input.drain(..start);
        Ok(())
    }

    fn handle(&mut self, kind: u8, flags: u8, request: u32, content: &[u8]) -> Result<(), Problem> {
        match kind {
            SETTINGS if flags & IS_ANSWER == 0 => self.send(SETTINGS, IS_ANSWER, 0, &[])?,
            PING if flags & IS_ANSWER == 0 => self.send(PING, IS_ANSWER, 0, content)?,
            GO_AWAY => return Err("the server wants us to connect again".into()),
            HEADERS | DATA => self.add_to_answer(kind, flags, request, content)?,
            // Without memory for headers, those that we leave out do not matter.
            MORE_HEADERS => {}
            RESET => {
                if let Some(answer) = self.find(request) {
                    answer.is_over = true;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn find(&mut self, request: u32) -> Option<&mut Answer> {
        self.answers
            .iter_mut()
            .find(|answer| answer.request == request)
    }

    fn add_to_answer(
        &mut self,
        kind: u8,
        flags: u8,
        request: u32,
        content: &[u8],
    ) -> Result<(), Problem> {
        let mut part = content;
        if flags & IS_PADDED != 0 {
            let (&filling, rest) = part.split_first().ok_or("damaged data")?;
            let length = rest.len().checked_sub(filling.into());
            part = &rest[..length.ok_or("damaged data")?];
        }
        if kind == HEADERS && flags & HAS_PRIORITY != 0 {
            part = part.get(5..).ok_or("damaged data")?;
        }
        if let Some(answer) = self.find(request) {
            answer.is_over |= flags & IS_LAST != 0;
            if kind == DATA {
                answer.data.extend_from_slice(part);
                if answer.data.len() > MAX_ANSWER {
                    return Err("the server sends too much".into());
                }
            } else if answer.status == 0 {
                answer.status = read_status(part).unwrap_or(1);
            }
        }
        if kind == DATA && !content.is_empty() {
            // Room for as much as this has used.
            let count = (content.len() as u32).to_be_bytes();
            if flags & IS_LAST == 0 {
                self.send(MORE_ROOM, 0, request, &count)?;
            }
            self.received += content.len() as u32;
            if self.received > ROOM / 4 {
                let received = core::mem::take(&mut self.received);
                self.send(MORE_ROOM, 0, 0, &received.to_be_bytes())?;
            }
        }
        Ok(())
    }

    /// The answer to a request once all of it is there: its status, and the content.
    pub fn take(&mut self, request: u32) -> Option<(u16, Vec<u8>)> {
        let place = self
            .answers
            .iter()
            .position(|answer| answer.request == request && answer.is_over)?;
        let answer = self.answers.swap_remove(place);
        Some((answer.status, answer.data))
    }

    /// The next message of an answer that goes on forever. Each has its length before
    /// it.
    pub fn take_message(&mut self, request: u32) -> Option<Vec<u8>> {
        let answer = self.find(request).filter(|answer| answer.status == 200)?;
        let length = u32::from_le_bytes(*answer.data.first_chunk()?) as usize;
        let message = answer.data.get(4..)?.get(..length)?.to_vec();
        answer.data.drain(..4 + length);
        Some(message)
    }

    pub fn input(&self) -> Wait<'_> {
        self.stream.input()
    }
}

/// Lengths up to 126 take one byte, and others go on in the next ones.
fn add_length(to: &mut Vec<u8>, length: usize) {
    if length < 127 {
        to.push(length as u8);
        return;
    }
    to.push(127);
    let mut rest = length - 127;
    while rest >= 128 {
        to.push(rest as u8 | 128);
        rest >>= 7;
    }
    to.push(rest as u8);
}

/// Reads the status, which is always the first header.
fn read_status(mut headers: &[u8]) -> Option<u16> {
    /// Where these are in the list that all clients and servers know.
    const KNOWN: [u16; 7] = [200, 204, 206, 304, 400, 404, 500];

    // Servers may say first how much they remember.
    while let [0x20..=0x3F, rest @ ..] = headers {
        headers = rest;
    }
    match headers {
        [first @ 0x88..=0x8E, ..] => Some(KNOWN[usize::from(first - 0x88)]),
        [0x08 | 0x18 | 0x48, 3, digits @ ..] => str::from_utf8(digits.get(..3)?).ok()?.parse().ok(),
        [0x08 | 0x18 | 0x48, length @ 0x82..=0x83, digits @ ..] => {
            read_short_digits(digits.get(..usize::from(length & 0x7F))?)
        }
        _ => None,
    }
}

/// Reads three digits that take 5 bits up to the two, and 6 after that.
fn read_short_digits(data: &[u8]) -> Option<u16> {
    let bit = |place: usize| data.get(place / 8).map(|byte| byte >> (7 - place % 8) & 1);
    let (mut place, mut status) = (0, 0);
    for _ in 0..3 {
        let mut take = |count: usize| {
            (0..count).try_fold(0u16, |bits, _| {
                place += 1;
                Some(bits << 1 | u16::from(bit(place - 1)?))
            })
        };
        let start = take(5)?;
        let digit = match start {
            0..=2 => start,
            12.. => (start << 1 | take(1)?).checked_sub(0x19 - 3)?,
            _ => return None,
        };
        status = status * 10 + u16::from(u8::try_from(digit).ok().filter(|&d| d < 10)?);
    }
    Some(status)
}

pub fn self_test() {
    let mut lengths = Vec::new();
    add_length(&mut lengths, 126);
    add_length(&mut lengths, 127 + 1300);
    assert_eq!(lengths, [126, 127, 0x94, 10]);
    assert_eq!(read_status(&[0x88, 0x5F]), Some(200));
    assert_eq!(read_status(&[0x20, 0x8D]), Some(404));
    assert_eq!(read_status(b"\x48\x03401"), Some(401));
    // "302" and "429" the short way: 0x19, 0, 2 and 0x1A, 2, 0x1F.
    assert_eq!(read_status(&[0x48, 0x82, 0x64, 0x02]), Some(302));
    assert_eq!(read_status(&[0x48, 0x83, 0x68, 0x4F, 0xFF]), Some(429));
    assert_eq!(read_status(&[]), None);
}

//! Relay servers, which bring packets to devices that cannot be reached directly. They
//! only see encrypted packets, and who they are for.

use crate::server::stream::{Problem, Server, Stream};
use crate::tunnel::disco::{open, seal};
use crate::tunnel::noise::{Key, Pair};
use alloc::format;
use alloc::vec::Vec;
use uno::network::Ipv4Addr;
use uno::screen::Wait;
use uno::tls::boxes::BoxKey;

const MAGIC: &[u8; 8] = b"DERP\xF0\x9F\x94\x91";
const HEADER: usize = 5;
const MAX_FRAME: usize = 1 << 17;

// What a frame has in it.
const SERVER_KEY: u8 = 0x01;
const CLIENT: u8 = 0x02;
const SERVER: u8 = 0x03;
const SEND: u8 = 0x04;
const RECEIVED: u8 = 0x05;
const IS_HOME: u8 = 0x07;
const PING: u8 = 0x12;
const PONG: u8 = 0x13;

/// A place with relay servers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub number: u16,
    pub name: alloc::string::String,
    pub server: Server,
    pub address: Option<Ipv4Addr>,
    /// Where it tells other devices their place, or zero.
    pub stun_port: u16,
    /// Nobody should choose it as their home.
    pub is_avoided: bool,
}

pub struct Relay {
    stream: Stream,
    input: Vec<u8>,
    /// When something came in for the last time.
    pub heard: u64,
}

impl Relay {
    /// Connects, and takes a while for that.
    pub fn new(region: &Region, own: &Pair) -> Result<Self, Problem> {
        let mut stream = region.server.connect(region.address)?;
        let input = stream.upgrade(&format!(
            "GET /derp HTTP/1.1\r\nHost: {}\r\nUpgrade: DERP\r\nConnection: Upgrade\r\n\r\n",
            region.server.host
        ))?;
        let mut relay = Self {
            stream,
            input,
            heard: uno::uptime(),
        };
        let hello = relay.wait_for(SERVER_KEY)?;
        let key = hello.strip_prefix(MAGIC).and_then(|key| key.first_chunk());
        let key = BoxKey::new(&own.secret, key.ok_or("this is no relay server")?);
        let mut about = br#"{"version":2,"CanAckPings":false}"#.to_vec();
        let content = [own.public.as_slice(), &seal(&key, &mut about)].concat();
        relay.send_frame(CLIENT, &[&content])?;
        let answer = relay.wait_for(SERVER)?;
        open(&key, &answer).ok_or("the relay server has the wrong key")?;
        Ok(relay)
    }

    fn wait_for(&mut self, kind: u8) -> Result<Vec<u8>, Problem> {
        loop {
            if let Some((found, content)) = self.next_frame()? {
                if found == kind {
                    return Ok(content);
                }
            } else if self.stream.receive(&mut self.input, 10_000)? == 0 {
                return Err("the relay server does not answer".into());
            }
        }
    }

    fn next_frame(&mut self) -> Result<Option<(u8, Vec<u8>)>, Problem> {
        let Some(&[kind, length @ ..]) = self.input.first_chunk::<HEADER>() else {
            return Ok(None);
        };
        let length = u32::from_be_bytes(length) as usize;
        if length > MAX_FRAME {
            return Err("the relay server sends too much".into());
        }
        let content = self.input[HEADER..].get(..length).map(<[u8]>::to_vec);
        if content.is_some() {
            self.input.drain(..HEADER + length);
        }
        Ok(content.map(|content| (kind, content)))
    }

    fn send_frame(&mut self, kind: u8, parts: &[&[u8]]) -> Result<(), Problem> {
        let length = parts.iter().map(|part| part.len()).sum::<usize>() as u32;
        let mut frame = Vec::with_capacity(HEADER + length as usize);
        frame.push(kind);
        frame.extend_from_slice(&length.to_be_bytes());
        parts.iter().for_each(|part| frame.extend_from_slice(part));
        self.stream.send(&frame)
    }

    /// Says whether others should look for this device here.
    pub fn set_home(&mut self, is_home: bool) -> Result<(), Problem> {
        self.send_frame(IS_HOME, &[&[is_home.into()]])
    }

    pub fn send(&mut self, to: &Key, packet: &[u8]) -> Result<(), Problem> {
        self.send_frame(SEND, &[to, packet])
    }

    /// Returns the packets that are there, and who they are from.
    pub fn receive(&mut self) -> Result<Vec<(Key, Vec<u8>)>, Problem> {
        let mut packets = Vec::new();
        while self.stream.receive(&mut self.input, 0)? > 0 {
            self.heard = uno::uptime();
            // Others want to do something as well.
            if self.input.len() > MAX_FRAME {
                break;
            }
        }
        while let Some((kind, content)) = self.next_frame()? {
            match kind {
                RECEIVED => {
                    if let Some((from, packet)) = content.split_first_chunk() {
                        packets.push((*from, packet.to_vec()));
                    }
                }
                PING => self.send_frame(PONG, &[&content])?,
                _ => {}
            }
        }
        Ok(packets)
    }

    pub fn input(&self) -> Wait<'_> {
        self.stream.input()
    }
}

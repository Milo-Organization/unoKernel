//! A connection to a server, which may be a secure one, and finding a server.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use uno::network::{self, Connection, Ipv4Addr};
use uno::screen::Wait;
use uno::{Error, tls};

/// Why something did not work, for the person to read.
pub type Problem = String;

/// How long a server may take for an answer, in milliseconds.
const PATIENCE: u64 = 10_000;

pub enum Stream {
    Plain(Connection),
    Secure(Box<tls::Connection>),
}

/// Where a server is. Without `is_secure`, others can read what goes there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub is_secure: bool,
    pub host: String,
    pub port: u16,
}

impl Server {
    /// Reads something like `https://example.com:8443`.
    pub fn parse(link: &str) -> Option<Self> {
        let link = link.trim_end_matches('/');
        let (is_secure, rest) = match link.split_once("://")? {
            ("https", rest) => (true, rest),
            ("http", rest) => (false, rest),
            _ => return None,
        };
        let (host, port) = match rest.split_once(':') {
            Some((host, port)) => (host, port.parse().ok()?),
            None => (rest, if is_secure { 443 } else { 80 }),
        };
        let is_fine = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        (!host.is_empty() && host.chars().all(is_fine)).then(|| Self {
            is_secure,
            host: host.into(),
            port,
        })
    }

    /// Connects, and takes a while for that. With an address, nobody has to look up
    /// the name.
    pub fn connect(&self, address: Option<Ipv4Addr>) -> Result<Stream, Problem> {
        let host = &self.host;
        let address = match address {
            Some(address) => address,
            None => network::look_up(host).map_err(|error| format!("{host}: {error}"))?,
        };
        let connection = Connection::new((address, self.port), PATIENCE);
        let connection = connection.map_err(|error| format!("{host}: {error}"))?;
        if !self.is_secure {
            return Ok(Stream::Plain(connection));
        }
        let secure = tls::Connection::new(connection, host, PATIENCE);
        let secure = secure.map_err(|problem| format!("{host}: {}", problem.message()))?;
        Ok(Stream::Secure(Box::new(secure)))
    }
}

impl Stream {
    /// Adds what comes in to `data`. Without a `timeout`, that is what is there
    /// already. Returns how much there was, and fails if the other end is done.
    pub fn receive(&mut self, data: &mut Vec<u8>, timeout: u64) -> Result<usize, Problem> {
        const PART: usize = 4096;

        let start = data.len();
        data.resize(start + PART, 0);
        let part = &mut data[start..];
        let result = match self {
            Self::Plain(connection) => connection.receive(part, timeout).map_err(Into::into),
            Self::Secure(connection) => connection.receive(part, timeout),
        };
        let count = match result {
            Ok(0) => Err("the server has ended the connection".into()),
            Ok(count) => Ok(count),
            Err(tls::Problem::Connection(Error::TimedOut)) => Ok(0),
            Err(problem) => Err(problem.message().into()),
        };
        data.truncate(start + count.as_ref().map_or(0, |&count| count));
        count
    }

    pub fn send(&mut self, data: &[u8]) -> Result<(), Problem> {
        let result = match self {
            Self::Plain(connection) => connection.send(data).map_err(Into::into),
            Self::Secure(connection) => connection.send(data),
        };
        result.map_err(|problem| problem.message().into())
    }

    pub fn input(&self) -> Wait<'_> {
        match self {
            Self::Plain(connection) => connection.input(),
            Self::Secure(connection) => connection.input(),
        }
    }

    /// Asks the server to talk something else than HTTP from now on. Returns what
    /// came after its answer already.
    pub fn upgrade(&mut self, request: &str) -> Result<Vec<u8>, Problem> {
        const MOST: usize = 16 * 1024;

        self.send(request.as_bytes())?;
        let mut answer = Vec::new();
        loop {
            if let Some(end) = answer.windows(4).position(|end| end == b"\r\n\r\n") {
                let line = answer.split(|&byte| byte == b'\r').next().unwrap_or(&[]);
                if !line.starts_with(b"HTTP/1.1 101") {
                    let line = String::from_utf8_lossy(line);
                    return Err(format!("the server says \"{line}\""));
                }
                answer.drain(..end + 4);
                return Ok(answer);
            }
            if answer.len() > MOST || self.receive(&mut answer, PATIENCE)? == 0 {
                return Err("the server does not answer".into());
            }
        }
    }
}

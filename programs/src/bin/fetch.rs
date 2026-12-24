//! Gets a page or a file from the web. The argument has the address, and can
//! have the name of a file to put it in, like "example.com/index.html page.html".
//! With "https://" before it, nobody on the way can read or change the page.

#![no_std]
#![no_main]

use core::fmt::Write;
use uno::network::{self, Connection};
use uno::tls::{self, Problem};
use uno::{files, print, println};

uno::program!(main);

const TIMEOUT: u64 = 10_000;

fn main(argument: &str) {
    let mut words = argument.split_whitespace();
    let Some(address) = words.next() else {
        println!("which page? for example \"example.com\"");
        uno::exit(1);
    };
    if let Err(problem) = fetch(address, words.next()) {
        println!("cannot get \"{address}\": {problem}");
        uno::exit(1);
    }
}

fn fetch(address: &str, file: Option<&str>) -> Result<(), &'static str> {
    let (is_secure, address) = match address.strip_prefix("https://") {
        Some(address) => (true, address),
        None => (false, address.strip_prefix("http://").unwrap_or(address)),
    };
    let split = address.find('/').unwrap_or(address.len());
    let (host, path) = address.split_at(split);
    let path = if path.is_empty() { "/" } else { path };
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, port.parse().map_err(|_| "the port is wrong")?),
        None => (host, if is_secure { 443 } else { 80 }),
    };

    let to = network::look_up(name).map_err(|error| error.message())?;
    let connection = Connection::new((to, port), TIMEOUT).map_err(|error| error.message())?;
    let mut link = if is_secure {
        let secure = tls::Connection::new(connection, name, TIMEOUT);
        Link::Secure(secure.map_err(Problem::message)?)
    } else {
        Link::Plain(connection)
    };
    // Version 1.0 means that the answer ends with the connection.
    write!(link, "GET {path} HTTP/1.0\r\nHost: {host}\r\n\r\n")
        .map_err(|_| "the connection is broken")?;

    if let Some(file) = file {
        files::write(file, b"").map_err(|error| error.message())?;
    }
    let mut output = Answer {
        file,
        header: [0; 16384],
        header_length: 0,
        is_content: false,
        size: 0,
        expected: None,
    };
    let mut buffer = [0; 4096];
    loop {
        match link.receive(&mut buffer) {
            Ok(0) => break,
            Ok(count) => output.add(&buffer[..count])?,
            // Some servers never say that this is the end, but the size does.
            Err(Problem::Cut) if output.is_content => {
                if output.expected.is_none() {
                    println!("(the server did not say whether this is all)");
                }
                break;
            }
            Err(problem) => return Err(problem.message()),
        }
    }
    if !output.is_content {
        return Err("the answer makes no sense");
    }
    if output.expected.is_some_and(|size| size != output.size) {
        return Err("the connection ended too early");
    }
    match file {
        Some(file) => println!("{} bytes are in \"{file}\"", output.size),
        None => println!(),
    }
    Ok(())
}

#[expect(clippy::large_enum_variant, reason = "there is only one")]
enum Link {
    Plain(Connection),
    Secure(tls::Connection),
}

impl Link {
    fn receive(&mut self, buffer: &mut [u8]) -> Result<usize, Problem> {
        match self {
            Self::Plain(connection) => Ok(connection.receive(buffer, TIMEOUT)?),
            Self::Secure(connection) => connection.receive(buffer, TIMEOUT),
        }
    }
}

impl Write for Link {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        match self {
            Self::Plain(connection) => (&*connection).write_str(text),
            Self::Secure(connection) => connection.write_str(text),
        }
    }
}

/// Splits what comes in into the header and the content.
struct Answer<'a> {
    file: Option<&'a str>,
    header: [u8; 16384],
    header_length: usize,
    is_content: bool,
    size: usize,
    /// How much there should be, if the server says so.
    expected: Option<usize>,
}

impl Answer<'_> {
    fn add(&mut self, data: &[u8]) -> Result<(), &'static str> {
        if self.is_content {
            return self.add_content(data);
        }
        for (place, &byte) in data.iter().enumerate() {
            let next = self.header.get_mut(self.header_length);
            *next.ok_or("the header is too long")? = byte;
            self.header_length += 1;
            if self.header[..self.header_length].ends_with(b"\r\n\r\n") {
                self.is_content = true;
                self.check_header()?;
                return self.add_content(&data[place + 1..]);
            }
        }
        Ok(())
    }

    /// The first line says whether it worked, like "HTTP/1.1 200 OK".
    fn check_header(&mut self) -> Result<(), &'static str> {
        let header = str::from_utf8(&self.header[..self.header_length]);
        let header = header.map_err(|_| "the header makes no sense")?;
        let mut lines = header.lines();
        let first = lines.next().unwrap_or("");
        let code = first.split(' ').nth(1).unwrap_or("");
        if code.starts_with('2') {
            self.expected = lines
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                .and_then(|(_, size)| size.trim().parse().ok());
            return Ok(());
        }
        println!("the server says: {first}");
        for line in lines {
            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case("location")
            {
                println!("it is at {} now", value.trim());
            }
        }
        Err("the server did not send it")
    }

    fn add_content(&mut self, data: &[u8]) -> Result<(), &'static str> {
        self.size += data.len();
        if let Some(file) = self.file {
            return files::append(file, data).map_err(|error| error.message());
        }
        for part in data.utf8_chunks() {
            print!("{}", part.valid());
        }
        Ok(())
    }
}

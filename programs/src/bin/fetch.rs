//! Gets a page or a file from the web. The argument has the address, and can
//! have the name of a file to put it in, like "example.com/index.html page.html".
//! It only knows HTTP, and not the encrypted HTTPS.

#![no_std]
#![no_main]

use core::fmt::Write;
use uno::network::{self, Connection};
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
    if address.starts_with("https:") {
        return Err("it is encrypted, which this program cannot read");
    }
    let address = address.strip_prefix("http://").unwrap_or(address);
    let split = address.find('/').unwrap_or(address.len());
    let (host, path) = address.split_at(split);
    let path = if path.is_empty() { "/" } else { path };
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, port.parse().map_err(|_| "the port is wrong")?),
        None => (host, 80),
    };

    let to = network::look_up(name).map_err(|error| error.message())?;
    let connection = Connection::new((to, port), TIMEOUT).map_err(|error| error.message())?;
    // Version 1.0 means that the answer ends with the connection.
    write!(&connection, "GET {path} HTTP/1.0\r\nHost: {host}\r\n\r\n")
        .map_err(|_| "the connection is broken")?;

    if let Some(file) = file {
        files::write(file, b"").map_err(|error| error.message())?;
    }
    let mut output = Answer {
        file,
        header: [0; 4096],
        header_length: 0,
        is_content: false,
        size: 0,
    };
    let mut buffer = [0; 4096];
    loop {
        match connection.receive(&mut buffer, TIMEOUT) {
            Ok(0) => break,
            Ok(count) => output.add(&buffer[..count])?,
            Err(error) => return Err(error.message()),
        }
    }
    if !output.is_content {
        return Err("the answer makes no sense");
    }
    match file {
        Some(file) => println!("{} bytes are in \"{file}\"", output.size),
        None => println!(),
    }
    Ok(())
}

/// Splits what comes in into the header and the content.
struct Answer<'a> {
    file: Option<&'a str>,
    header: [u8; 4096],
    header_length: usize,
    is_content: bool,
    size: usize,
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
    fn check_header(&self) -> Result<(), &'static str> {
        let header = str::from_utf8(&self.header[..self.header_length]);
        let header = header.map_err(|_| "the header makes no sense")?;
        let mut lines = header.lines();
        let first = lines.next().unwrap_or("");
        let code = first.split(' ').nth(1).unwrap_or("");
        if code.starts_with('2') {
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

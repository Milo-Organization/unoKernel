//! A small web server. It lets others look at the files in the current folder,
//! until a key is pressed. The argument can have a port, which is 80 otherwise.

#![no_std]
#![no_main]

use core::fmt::{self, Write};
use uno::files::{self, MAX_PATH};
use uno::network::{self, Connection, Listener};
use uno::{Error, println};

uno::program!(main);

const TIMEOUT: u64 = 5000;

fn main(argument: &str) {
    let port = if argument.is_empty() {
        80
    } else {
        argument.parse().unwrap_or(0)
    };
    let listener = match Listener::new(port) {
        Ok(listener) => listener,
        Err(error) => {
            println!("cannot use this port: {error}");
            uno::exit(1);
        }
    };
    match network::own_address() {
        Ok(address) => println!("open http://{address}:{port}/ on another device"),
        Err(error) => println!("nobody can connect yet: {error}"),
    }
    println!("press any key to stop");
    while uno::read_key_within(0).is_none() {
        match listener.accept(200) {
            Ok(connection) => {
                // Those who leave early do not need an answer.
                let _ = answer(&connection);
            }
            Err(Error::TimedOut) => {}
            Err(error) => {
                println!("something went wrong: {error}");
                uno::exit(1);
            }
        }
    }
}

fn answer(connection: &Connection) -> Result<(), Error> {
    let mut question = [0; 2048];
    let mut length = 0;
    // It ends with an empty line.
    while !question[..length].ends_with(b"\r\n\r\n") {
        let count = connection.receive(&mut question[length..], TIMEOUT)?;
        if count == 0 {
            return Ok(());
        }
        length += count;
    }
    let question = str::from_utf8(&question[..length]).unwrap_or("");
    let mut words = question.split(' ');
    let (method, asked) = (words.next(), words.next().unwrap_or(""));
    if let Ok((from, _)) = connection.other_end() {
        println!("{from} asks for {asked}");
    }
    let mut path = [0; MAX_PATH];
    let path = read_link(asked, &mut path).unwrap_or("..");
    // Paths from others start at the current folder, and stay in there.
    let path = path.trim_start_matches('/');
    let is_outside = path.split('/').any(|part| part == "..");
    if method != Some("GET") || is_outside {
        return send_page(connection, "400 Bad Request", "That is not possible.");
    }
    let path = if path.is_empty() { "." } else { path };
    match files::describe(path) {
        Ok(info) if info.is_folder() => send_folder(connection, path),
        Ok(info) => {
            start(connection, "200 OK", "application/octet-stream")?;
            let mut buffer = [0; 4096];
            let mut offset = 0;
            while offset < info.size {
                let count = files::read(path, offset, &mut buffer)?;
                if count == 0 {
                    break;
                }
                connection.send(&buffer[..count])?;
                offset += count as u64;
            }
            Ok(())
        }
        Err(_) => send_page(connection, "404 Not Found", "There is no such file."),
    }
}

/// Signs in links can be written as a number, like %20 for a space.
fn read_link<'a>(link: &str, buffer: &'a mut [u8]) -> Option<&'a str> {
    let mut link = link.bytes();
    let mut length = 0;
    while let Some(byte) = link.next() {
        let mut digit = || char::from(link.next()?).to_digit(16);
        *buffer.get_mut(length)? = match byte {
            b'%' => (digit()? * 16 + digit()?) as u8,
            byte => byte,
        };
        length += 1;
    }
    str::from_utf8(&buffer[..length]).ok()
}

struct InLink<'a>(&'a str);

impl fmt::Display for InLink<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for byte in self.0.bytes() {
            match byte {
                b'/' | b'.' | b'-' | b'_' => f.write_char(byte.into())?,
                byte if byte.is_ascii_alphanumeric() => f.write_char(byte.into())?,
                byte => write!(f, "%{byte:02X}")?,
            }
        }
        Ok(())
    }
}

/// Some signs would mean something else in a page.
struct InPage<'a>(&'a str);

impl fmt::Display for InPage<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for character in self.0.chars() {
            match character {
                '<' | '>' | '&' | '"' => write!(f, "&#{};", character as u32)?,
                character => f.write_char(character)?,
            }
        }
        Ok(())
    }
}

fn start(connection: &Connection, result: &str, kind: &str) -> Result<(), Error> {
    let mut connection = connection;
    write!(
        connection,
        "HTTP/1.0 {result}\r\nContent-Type: {kind}\r\nConnection: close\r\n\r\n"
    )
    .map_err(|_| Error::Disconnected)
}

fn send_page(connection: &Connection, result: &str, text: &str) -> Result<(), Error> {
    start(connection, result, "text/plain; charset=utf-8")?;
    connection.send(text.as_bytes())
}

fn send_folder(connection: &Connection, path: &str) -> Result<(), Error> {
    let mut place = [0; MAX_PATH];
    start(connection, "200 OK", "text/html; charset=utf-8")?;
    let mut page = connection;
    let mut is_sent = write!(page, "<h1>{}</h1><ul>", InPage(files::folder(&mut place)));
    for entry in files::list(path) {
        let entry = entry?;
        let folder = if path == "." { "" } else { path };
        let end = if entry.is_folder() { "/" } else { "" };
        let name = entry.name();
        let slash = if folder.is_empty() || folder.ends_with('/') {
            ""
        } else {
            "/"
        };
        is_sent = is_sent.and_then(|()| {
            write!(
                page,
                "<li><a href=\"/{}{slash}{}{end}\">{}{end}</a>",
                InLink(folder),
                InLink(name),
                InPage(name)
            )
        });
    }
    is_sent.map_err(|_| Error::Disconnected)
}

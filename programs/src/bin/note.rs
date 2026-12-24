//! Keeps notes in a file of the user, where they survive turning the device off. Without an
//! argument, it shows them.

#![no_std]
#![no_main]

use core::fmt::Write;
use uno::users::{self, Folder};
use uno::{Error, files, print, println};

uno::program!(main);

fn file() -> Folder {
    let mut path = users::home();
    // Names of users are short enough.
    let _ = path.write_str("/notes.txt");
    path
}

fn main(argument: &str) {
    let result = if argument.is_empty() {
        show()
    } else {
        add(argument)
    };
    if let Err(error) = result {
        println!("this did not work: {error}");
        uno::exit(1);
    }
}

fn add(note: &str) -> Result<(), Error> {
    let file = file();
    files::append(file.as_str(), note.as_bytes())?;
    files::append(file.as_str(), b"\n")?;
    println!("saved in {}", file.as_str());
    Ok(())
}

fn show() -> Result<(), Error> {
    let file = file();
    let mut buffer = [0; 512];
    let mut offset = 0;
    loop {
        match files::read(file.as_str(), offset, &mut buffer) {
            Err(Error::NotFound) => {
                println!("there are no notes yet, add one with: run note {{text}}");
                return Ok(());
            }
            Ok(0) => return Ok(()),
            Ok(count) => {
                for chunk in buffer[..count].utf8_chunks() {
                    print!("{}", chunk.valid());
                }
                offset += count as u64;
            }
            Err(error) => return Err(error),
        }
    }
}

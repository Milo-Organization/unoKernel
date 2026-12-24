//! Keeps notes in a file, where they survive turning the device off. Without an
//! argument, it shows them.

#![no_std]
#![no_main]

use uno::{Error, files, print, println};

uno::program!(main);

const FILE: &str = "/notes.txt";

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
    files::append(FILE, note.as_bytes())?;
    files::append(FILE, b"\n")?;
    println!("saved in {FILE}");
    Ok(())
}

fn show() -> Result<(), Error> {
    let mut buffer = [0; 512];
    let mut offset = 0;
    loop {
        match files::read(FILE, offset, &mut buffer) {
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

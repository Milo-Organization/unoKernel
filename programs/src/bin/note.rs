//! Keeps a note in the storage, where it survives turning the device off.
//! Without an argument, it shows the note.

#![no_std]
#![no_main]

use uno::{BLOCK_SIZE, Error, println, storage};

uno::program!(main);

/// At the start of our block, to know that the rest is a note.
const MARK: &[u8] = b"uno note\n";

fn main(argument: &str) {
    if let Err(error) = run(argument) {
        match error {
            Error::NoStorage => println!("no disk has a partition for unoKernel"),
            error => println!("this did not work: {error:?}"),
        }
        uno::exit(1);
    }
}

fn run(argument: &str) -> Result<(), Error> {
    // The last one is the least likely to be in someone's way.
    let block = storage::size()?.checked_sub(1).ok_or(Error::NoStorage)?;
    let mut data = [0; BLOCK_SIZE];
    storage::read(block, &mut data)?;
    let is_empty = data.iter().all(|&byte| byte == 0);
    if !is_empty && !data.starts_with(MARK) {
        println!("another program uses this place");
        uno::exit(1);
    }

    if !argument.is_empty() {
        data.fill(0);
        data[..MARK.len()].copy_from_slice(MARK);
        data[MARK.len()..][..argument.len()].copy_from_slice(argument.as_bytes());
        storage::write(block, &data)?;
        println!("saved");
    } else if is_empty {
        println!("there is no note yet, add one with: run note {{text}}");
    } else {
        let text = data[MARK.len()..].split(|&byte| byte == 0).next();
        println!("{}", str::from_utf8(text.unwrap_or(&[])).unwrap_or(""));
    }
    Ok(())
}

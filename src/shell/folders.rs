//! Commands for files and folders.

use super::{LINE_LENGTH, people};
use crate::abi::{BLOCK_SIZE, Error};
use crate::input::keyboard::{self, Key};
use crate::storage::{
    files,
    unofs::{self, Path},
};
use crate::{
    print, println,
    process::task,
    users::{self, User},
};

/// Splits off the first part. It can have spaces if it is in quotes.
pub(super) fn split_path(line: &str) -> (&str, &str) {
    let split = match line.strip_prefix('"') {
        Some(rest) => rest.split_once('"'),
        None => line.split_once(' '),
    };
    let (path, rest) = split.unwrap_or((line, ""));
    (path, rest.trim_start())
}

/// Does something with a path that someone typed, and says if it did not work.
pub(super) fn report(path: &str, action: impl FnOnce(&Path) -> Result<(), Error>) {
    let path = path
        .strip_prefix('"')
        .and_then(|path| path.strip_suffix('"'))
        .unwrap_or(path);
    if let Err(error) = task::folder().join(path).and_then(|path| action(&path)) {
        println!("this did not work: {error}");
    }
}

/// The same, but no path does not mean the current folder.
pub(super) fn with_path(path: &str, action: impl FnOnce(&Path) -> Result<(), Error>) {
    if path.is_empty() {
        println!("which file or folder?");
    } else {
        report(path, action);
    }
}

pub(super) fn with_two_paths(line: &str, action: impl FnOnce(&Path, &Path) -> Result<(), Error>) {
    let (from, to) = split_path(line);
    if from.is_empty() || to.is_empty() {
        println!("this needs two paths, with \"quotes\" if there are spaces in them");
        return;
    }
    report(to, |to| action(&task::folder().join(from)?, to));
}

pub(super) fn list_folder(path: &Path) -> Result<(), Error> {
    let mut place = 0;
    while let Some((next, entry)) = files::list(path, place)? {
        if entry.is_folder() {
            println!("  {:>12}  {}", "folder", entry.name());
        } else {
            println!("  {:>12}  {}", entry.size, entry.name());
        }
        place = next;
    }
    if place == 0 {
        println!("it is empty");
    }
    Ok(())
}

pub(super) fn change_folder(path: &Path) -> Result<(), Error> {
    if !files::describe(path)?.is_folder() {
        return Err(Error::NotAFolder);
    }
    task::set_folder(*path);
    Ok(())
}

pub(super) fn show_file(path: &Path) -> Result<(), Error> {
    let mut buffer = [0; BLOCK_SIZE];
    let (mut offset, mut last) = (0, b'\n');
    loop {
        let count = files::read(path, offset, &mut buffer)?;
        if count == 0 || keyboard::take_key() == Some(Key::Stop) {
            break;
        }
        for chunk in buffer[..count].utf8_chunks() {
            print!("{}", chunk.valid());
            if !chunk.invalid().is_empty() {
                print!("?");
            }
        }
        offset += count as u64;
        last = buffer[count - 1];
        // Big files take a while.
        task::give_way();
    }
    if last != b'\n' {
        println!();
    }
    Ok(())
}

pub(super) fn write_file(line: &str, is_new: bool) {
    let (path, text) = split_path(line);
    if path.is_empty() {
        println!("which file?");
        return;
    }
    let mut data = [0; LINE_LENGTH + 1];
    data[..text.len()].copy_from_slice(text.as_bytes());
    data[text.len()] = b'\n';
    let data = &data[..text.len() + 1];
    report(path, |path| {
        let (length, mut source) = (data.len() as u64, unofs::from_slice(data));
        if is_new {
            files::replace(path, length, &mut source)
        } else {
            files::write(path, None, length, &mut source)
        }
    });
}

pub(super) fn format_storage(answer: &str) {
    if unofs::state() == unofs::State::Missing {
        println!("{}", Error::NoStorage);
    } else if task::user() != User::ROOT {
        println!("{}, try \"sudo format\"", Error::NotAllowed);
    } else if answer != "yes" {
        println!("this deletes everything on the unoKernel partition, for good");
        println!("if that is what you want, type \"sudo format yes\"");
    } else {
        match unofs::format() {
            Ok(()) => {
                // All users are gone as well, so this starts from the beginning.
                people::sign_out();
                match users::init() {
                    Ok(()) => println!("done"),
                    Err(error) => println!("the users have no folders: {error}"),
                }
            }
            Err(error) => println!("this did not work: {error}"),
        }
    }
}

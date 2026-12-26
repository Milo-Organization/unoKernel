//! Files and folders, which are still there after the device was off.
//!
//! Paths have slashes between their parts. They start at the current folder, or
//! at the top if there is a slash in front. Capital letters do not matter.

use crate::abi::{self, END, Transfer};
pub use crate::abi::{FileInfo, MAX_NAME, MAX_PATH};
use crate::{Error, call, call_with_text};

fn transfer(
    number: u64,
    path: &str,
    offset: u64,
    address: u64,
    length: usize,
) -> Result<usize, Error> {
    let transfer = Transfer {
        path: [path.as_ptr() as u64, path.len() as u64],
        offset,
        data: [address, length as u64],
    };
    // SAFETY: the callers pass on a buffer with this length, which they may
    // change if the kernel does that.
    let count = unsafe { call(number, [&raw const transfer as u64, 0, 0, 0]) }?;
    Ok(count as usize)
}

/// Reads from an offset in a file until the buffer is full or the file ends.
/// Returns how much that was.
pub fn read(path: &str, offset: u64, buffer: &mut [u8]) -> Result<usize, Error> {
    let address = buffer.as_mut_ptr() as u64;
    transfer(abi::READ_FILE, path, offset, address, buffer.len())
}

/// Gives a file new contents, or makes it. If the power fails in the middle,
/// all of the old contents are still there.
pub fn write(path: &str, data: &[u8]) -> Result<(), Error> {
    let address = data.as_ptr() as u64;
    transfer(abi::REPLACE_FILE, path, 0, address, data.len()).map(|_| ())
}

/// Writes to a part of a file, which can get longer.
pub fn write_at(path: &str, offset: u64, data: &[u8]) -> Result<(), Error> {
    let address = data.as_ptr() as u64;
    transfer(abi::WRITE_FILE, path, offset, address, data.len()).map(|_| ())
}

/// Adds something at the end of a file.
pub fn append(path: &str, data: &[u8]) -> Result<(), Error> {
    write_at(path, END, data)
}

pub fn make_folder(path: &str) -> Result<(), Error> {
    call_with_text(abi::MAKE_FOLDER, path, 0, 0).map(|_| ())
}

/// Deletes a file or an empty folder.
pub fn remove(path: &str) -> Result<(), Error> {
    call_with_text(abi::REMOVE, path, 0, 0).map(|_| ())
}

/// Moves a file or folder, or gives it another name.
pub fn move_to(from: &str, to: &str) -> Result<(), Error> {
    call_with_text(abi::MOVE, from, to.as_ptr() as u64, to.len() as u64).map(|_| ())
}

pub fn describe(path: &str) -> Result<FileInfo, Error> {
    let mut info = FileInfo::EMPTY;
    call_with_text(abi::DESCRIBE, path, &raw mut info as u64, 0)?;
    Ok(info)
}

/// Goes through everything in a folder, in no special order. It ends after
/// the first error.
pub fn list(path: &str) -> List<'_> {
    List {
        path,
        next: Some(0),
    }
}

pub struct List<'a> {
    path: &'a str,
    next: Option<u64>,
}

impl Iterator for List<'_> {
    type Item = Result<FileInfo, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let place = self.next.take()?;
        let mut info = FileInfo::EMPTY;
        match call_with_text(abi::LIST, self.path, &raw mut info as u64, place) {
            Ok(0) => None,
            Ok(next) => {
                self.next = Some(next);
                Some(Ok(info))
            }
            Err(error) => Some(Err(error)),
        }
    }
}

/// Changes the folder where paths start.
pub fn set_folder(path: &str) -> Result<(), Error> {
    call_with_text(abi::SET_FOLDER, path, 0, 0).map(|_| ())
}

/// The path of the current folder.
pub fn folder(buffer: &mut [u8; MAX_PATH]) -> &str {
    let arguments = [buffer.as_mut_ptr() as u64, MAX_PATH as u64, 0, 0];
    // SAFETY: the buffer has this size.
    let length = unsafe { call(abi::GET_FOLDER, arguments) }.unwrap_or(0);
    str::from_utf8(&buffer[..length as usize]).unwrap_or("/")
}

/// How much room the kernel's own disk has, and how much of that is free, in
/// bytes.
pub fn space() -> Result<(u64, u64), Error> {
    space_at("/")
}

/// The same for the disk that a path is on.
pub fn space_at(path: &str) -> Result<(u64, u64), Error> {
    let (address, length) = (path.as_ptr() as u64, path.len() as u64);
    // SAFETY: the text stays there until the calls return.
    let get = |which| unsafe { call(abi::SPACE, [which, address, length, 0]) };
    Ok((get(0)?, get(1)?))
}

//! Calls for files, and for text on the screen.

use super::{read_fields, read_memory, read_path, terminal, write_memory};
use crate::abi::{BLOCK_SIZE, Error, FileInfo, Transfer};
use crate::storage::{
    files,
    unofs::{self, Path},
};
use crate::{network::sockets, print, process::task};

pub(super) fn read_transfer(address: u64) -> Result<Transfer, Error> {
    let [path, path_length, offset, data, length] = read_fields(address)?;
    // Adding offsets to it must not start over at zero.
    data.checked_add(length).ok_or(Error::BadAddress)?;
    Ok(Transfer {
        path: [path, path_length],
        offset,
        data: [data, length],
    })
}

pub(super) fn read_file(transfer: &Transfer) -> Result<u64, Error> {
    let path = read_path(transfer.path[0], transfer.path[1])?;
    let [address, length] = transfer.data;
    let mut buffer = [0; BLOCK_SIZE];
    let mut done = 0;
    loop {
        let offset = transfer.offset.saturating_add(done);
        // Going on at the start of a block means reading each of them once.
        let whole = BLOCK_SIZE as u64 - offset % BLOCK_SIZE as u64;
        let part = &mut buffer[..whole.min(length - done) as usize];
        let count = files::read(&path, offset, part)?;
        write_memory(address + done, &part[..count])?;
        done += count as u64;
        if count == 0 || done == length || task::is_stopping() {
            return Ok(done);
        }
    }
}

pub(super) fn write_file(
    transfer: &Transfer,
    write: impl FnOnce(&Path, u64, unofs::Source) -> Result<(), Error>,
) -> Result<u64, Error> {
    let path = read_path(transfer.path[0], transfer.path[1])?;
    let [address, length] = transfer.data;
    write(&path, length, &mut |offset, buffer| {
        read_memory(address + offset, buffer)
    })?;
    Ok(length)
}

pub(super) fn write_info(address: u64, entry: &unofs::Entry) -> Result<(), Error> {
    const NAME: usize = core::mem::offset_of!(FileInfo, name_bytes);

    let name = entry.name().as_bytes();
    let mut data = [0; size_of::<FileInfo>()];
    data[..8].copy_from_slice(&entry.size.to_le_bytes());
    data[8..16].copy_from_slice(&entry.changed.to_le_bytes());
    data[16..20].copy_from_slice(&u32::from(entry.is_folder()).to_le_bytes());
    data[20..24].copy_from_slice(&(name.len() as u32).to_le_bytes());
    data[NAME..NAME + name.len()].copy_from_slice(name);
    write_memory(address, &data)
}

/// Shows the start of a text, as much as fits in the buffer.
pub(super) fn write(address: u64, length: u64) -> Result<u64, Error> {
    let mut buffer = [0; 512];
    let length = length.min(buffer.len() as u64) as usize;
    let buffer = &mut buffer[..length];
    read_memory(address, buffer)?;
    let text = match str::from_utf8(buffer) {
        Ok(text) => text,
        // The buffer can end in the middle of a character.
        Err(error) if error.valid_up_to() > 0 => {
            str::from_utf8(&buffer[..error.valid_up_to()]).unwrap_or("")
        }
        Err(_) => return Err(Error::BadArgument),
    };
    match terminal() {
        Some(terminal) => sockets::write_to_terminal(terminal, text.as_bytes())?,
        None => print!("{text}"),
    }
    Ok(text.len() as u64)
}

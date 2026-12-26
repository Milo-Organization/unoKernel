//! Moves data between the kernel and a program, and checks it.

use crate::abi::{self, Error};
use crate::cpu::paging::PROGRAMS;
use crate::storage::unofs::Path;
use crate::{process::program, process::task};
use core::net::Ipv4Addr;

/// Where in physical memory a 32-bit number of the program is. That is the same
/// for all programs that share it.
pub(super) fn number_place(address: u64) -> Result<u64, Error> {
    if !address.is_multiple_of(4) {
        return Err(Error::BadArgument);
    }
    program::add_stack(address, 4);
    task::with_program(|program| {
        Some(address)
            .filter(|address| PROGRAMS.contains(address))
            .and_then(|address| program.space.look_up(address))
            .map(|page| page.physical)
            .ok_or(Error::BadAddress)
    })?
}

pub(super) fn port(number: u64) -> Result<u16, Error> {
    u16::try_from(number).map_err(|_| Error::BadArgument)
}

pub(super) fn place_to_code((address, port): (Ipv4Addr, u16)) -> u64 {
    u64::from(address.to_bits()) << 16 | u64::from(port)
}

pub(super) fn read_memory(address: u64, buffer: &mut [u8]) -> Result<(), Error> {
    program::add_stack(address, buffer.len() as u64);
    task::with_program(|program| program.space.read_program(address, buffer))?
}

pub(super) fn write_memory(address: u64, data: &[u8]) -> Result<(), Error> {
    program::add_stack(address, data.len() as u64);
    task::with_program(|program| program.space.write_program(address, data))?
}

pub(super) fn read_text(address: u64, length: u64, buffer: &mut [u8]) -> Result<&str, Error> {
    let length = usize::try_from(length).map_err(|_| Error::BadArgument)?;
    let buffer = buffer.get_mut(..length).ok_or(Error::BadArgument)?;
    read_memory(address, buffer)?;
    str::from_utf8(buffer).map_err(|_| Error::BadArgument)
}

pub(super) fn read_path(address: u64, length: u64) -> Result<Path, Error> {
    let mut buffer = [0; abi::MAX_PATH];
    task::folder().join(read_text(address, length, &mut buffer)?)
}

/// # Safety
/// The type must not have gaps between its fields, which could have something in
/// them that is not for programs.
pub(super) unsafe fn write_struct<T: Copy>(address: u64, value: &T) -> Result<u64, Error> {
    // SAFETY: these are all of its bytes, and the caller promises that they have
    // values.
    let bytes = unsafe {
        core::slice::from_raw_parts(core::ptr::from_ref(value).cast::<u8>(), size_of::<T>())
    };
    write_memory(address, bytes).map(|()| 0)
}

/// Reads numbers with 64 bits.
pub(super) fn read_fields<const N: usize>(address: u64) -> Result<[u64; N], Error> {
    let mut data = [[0; 8]; N];
    read_memory(address, data.as_flattened_mut())?;
    Ok(data.map(u64::from_le_bytes))
}

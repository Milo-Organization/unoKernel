//! Memory straight from the kernel, and random numbers.

use crate::{Error, PAGE_SIZE, abi, call};

/// Adds memory, filled with zeros. It is there until the program ends. `Heap` can
/// also give memory back.
pub fn allocate(pages: usize) -> Result<&'static mut [u8], Error> {
    // SAFETY: the kernel returns new memory, which nothing else uses.
    unsafe {
        let start = call(abi::ALLOCATE, [pages as u64, 0, 0, 0])?;
        Ok(core::slice::from_raw_parts_mut(
            start as *mut u8,
            pages * PAGE_SIZE,
        ))
    }
}

/// Fills a buffer with random numbers that nobody can guess.
pub fn fill_with_random(buffer: &mut [u8]) {
    let arguments = [buffer.as_mut_ptr() as u64, buffer.len() as u64, 0, 0];
    // SAFETY: the buffer has this length.
    let result = unsafe { call(abi::RANDOM, arguments) };
    // Going on would mean using keys that anyone can guess.
    assert!(result.is_ok(), "there are no random numbers");
}

pub fn random_number() -> u64 {
    let mut bytes = [0; 8];
    fill_with_random(&mut bytes);
    u64::from_le_bytes(bytes)
}

/// The size of the device's memory, and how much of that is free, in bytes.
pub fn memory() -> (u64, u64) {
    // SAFETY: this takes no addresses.
    let get = |what| unsafe { call(abi::MEMORY, [what, 0, 0, 0]) }.unwrap_or(0);
    (get(0), get(1))
}

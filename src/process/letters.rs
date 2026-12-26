//! The letters of many languages. They are in a file next to the programs, and all
//! programs look into the same copy of it.

use crate::FRAMES;
use crate::abi::Error;
use crate::cpu::paging::{Access, MapError};
use crate::memory::frames::FRAME_SIZE;
use crate::process::program::Growth;
use crate::process::task;
use crate::util::sync::BootCell;

static FILE: BootCell<&[u8]> = BootCell::new(&[]);

/// # Safety
/// Must be called once, before anything else here. The file has to start at the start
/// of a page, and nothing else can be in its last one.
pub unsafe fn init(file: Option<&'static [u8]>) {
    // SAFETY: nothing has read this yet.
    unsafe { *FILE.get_mut() = file.unwrap_or(&[]) };
}

/// The size of the file in bytes.
pub fn size() -> Result<u64, Error> {
    let size = FILE.get().len() as u64;
    (size > 0).then_some(size).ok_or(Error::NotFound)
}

/// Lets the running program read the file, and returns the address there. It stays
/// until the program ends.
pub fn attach() -> Result<u64, Error> {
    let pages = size()?.div_ceil(FRAME_SIZE);
    let growth = Growth::start(pages)?;
    let start = FILE.get().as_ptr() as u64;
    // Only one thread at a time gets here, so it is there once at most.
    let known = task::with_program(|program| {
        if program.letters.is_some() {
            return Ok(program.letters);
        }
        for index in 0..pages {
            let page = index * FRAME_SIZE;
            let mut frames = FRAMES.lock();
            let space = &mut program.space;
            let result = space.lend_page(
                growth.address + page,
                start + page,
                Access::ReadOnly,
                &mut frames,
            );
            if let Err(error) = result {
                // No thread knows the address yet, so nobody has used these.
                for index in 0..index {
                    let _ = space.remove_program_page(growth.address + index * FRAME_SIZE);
                }
                return Err(match error {
                    MapError::OutOfMemory => Error::OutOfMemory,
                    _ => Error::BadAddress,
                });
            }
        }
        program.letters = Some(growth.address);
        Ok(None)
    })??;
    if let Some(known) = known {
        return Ok(known);
    }
    let address = growth.address;
    growth.finish();
    Ok(address)
}

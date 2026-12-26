//! Calls for memory.

use crate::abi::{self, Error, PAGE_SIZE};
use crate::cpu::paging::Access;
use crate::memory::frames::Frame as MemoryFrame;
use crate::process::program::Growth;
use crate::{FRAMES, process::program, process::task};

/// How many pages to add or remove before others get a turn.
pub(super) const PAGES_AT_ONCE: u64 = 256;

/// Adds pages to the program, and returns the address of the first one.
pub(super) fn allocate(pages: u64) -> Result<u64, Error> {
    let free = FRAMES.lock().free_frames() as u64;
    if pages <= program::MOST_PAGES && free.saturating_sub(program::RESERVED_FRAMES) < pages {
        return Err(Error::OutOfMemory);
    }
    let growth = Growth::start(pages)?;
    let start = growth.address;
    let mut done = 0;
    while done < pages {
        let count = PAGES_AT_ONCE.min(pages - done);
        let mut added = 0;
        let result = task::with_program(|program| {
            let mut frames = FRAMES.lock();
            if (frames.free_frames() as u64) < program::RESERVED_FRAMES {
                return Err(Error::OutOfMemory);
            }
            for page in done..done + count {
                let address = start + page * PAGE_SIZE as u64;
                program
                    .space
                    .add_program_page(address, Access::ReadWrite, &mut frames)
                    .map_err(|_| Error::OutOfMemory)?;
                added += 1;
            }
            Ok(())
        })?;
        done += added;
        // Small pieces are too common to stop for each of them.
        if pages > PAGES_AT_ONCE {
            task::give_way();
        }
        let is_stopping = task::is_stopping();
        if result.is_err() || is_stopping {
            remove_pages(start, done)?;
            result?;
            return Err(Error::Stopping);
        }
    }
    growth.finish();
    Ok(start)
}

/// Checks that all of these pages came from `allocate`.
pub(super) fn check_owned(address: u64, pages: u64) -> Result<(), Error> {
    let size = pages
        .checked_mul(PAGE_SIZE as u64)
        .filter(|&size| size > 0 && address.is_multiple_of(PAGE_SIZE as u64))
        .ok_or(Error::BadArgument)?;
    // The rest of a program's memory always stays.
    let end = address
        .checked_add(size)
        .filter(|&end| address >= program::MEMORY && end <= program::MEMORY_END)
        .ok_or(Error::BadAddress)?;
    task::with_program(|program| {
        let mut all = (address..end).step_by(PAGE_SIZE);
        let owns_all = all.all(|page| program.space.owns_page(page));
        owns_all.then_some(()).ok_or(Error::BadAddress)
    })?
}

/// Gives back what `allocate` added.
pub(super) fn release(address: u64, pages: u64) -> Result<u64, Error> {
    check_owned(address, pages)?;
    remove_pages(address, pages)?;
    Ok(0)
}

pub(super) fn protect(address: u64, pages: u64, access: u64) -> Result<u64, Error> {
    let access = match access {
        abi::access::NOTHING => Access::Nothing,
        abi::access::READ => Access::ReadOnly,
        abi::access::WRITE => Access::ReadWrite,
        abi::access::RUN => Access::Execute,
        _ => return Err(Error::BadArgument),
    };
    check_owned(address, pages)?;
    task::with_program(|program| {
        for page in 0..pages {
            // All of them are there.
            let address = address + page * PAGE_SIZE as u64;
            let _ = program.space.protect_page(address, access);
        }
    })?;
    task::forget_pages();
    Ok(0)
}

pub(super) fn remove_pages(address: u64, pages: u64) -> Result<(), Error> {
    let mut removed = [0; PAGES_AT_ONCE as usize];
    let mut done = 0;
    while done < pages {
        let count = PAGES_AT_ONCE.min(pages - done);
        let mut length = 0;
        task::with_program(|program| {
            for page in done..done + count {
                let address = address + page * PAGE_SIZE as u64;
                // Another thread may have been faster.
                if program.space.owns_page(address)
                    && let Ok(page) = program.space.remove_program_page(address)
                {
                    removed[length] = page;
                    length += 1;
                }
            }
        })?;
        task::forget_pages();
        let mut frames = FRAMES.lock();
        for &page in &removed[..length] {
            // SAFETY: it belonged to the program, which cannot reach it any more
            // on any processor.
            frames.free(unsafe { MemoryFrame::from_address(page) });
        }
        drop(frames);
        done += count;
        if pages > PAGES_AT_ONCE {
            task::give_way();
        }
    }
    task::with_program(|program| program.first_free = program.first_free.min(address))
}

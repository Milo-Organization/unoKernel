//! System calls: what programs can ask the kernel to do. See `abi.rs` for what
//! each of them means.
//!
//! Nothing that a program passes in can be trusted. The kernel looks up every
//! address in the program's own page tables, and never uses one directly.

use crate::abi::{self, BLOCK_SIZE, Ending, Error, PAGE_SIZE};
use crate::cpu::{Frame, interrupts, timer};
use crate::{disk, firmware, keyboard, log, print, program, task};

/// Handles the call that a frame describes, and puts the result in it.
pub fn handle(frame: &mut Frame) {
    // SAFETY: the program was running with interrupts on.
    unsafe { interrupts::enable() };
    let (number, arguments) = frame.system_call();
    frame.set_result(match call(number, arguments) {
        Ok(result) => result,
        Err(error) => error as i64 as u64,
    });
}

fn call(number: u64, [a, b, c, d]: [u64; 4]) -> Result<u64, Error> {
    match number {
        abi::EXIT => task::finish(Ending::Exited(a as u32)),
        abi::WRITE => write(a, b),
        abi::READ_KEY => {
            let until = (a != abi::FOREVER).then(|| timer::milliseconds().saturating_add(a));
            keyboard::read_key(until)
                .map(|key| key.character().into())
                .ok_or(Error::TimedOut)
        }
        abi::CLEAR => {
            log::clear_screen();
            Ok(0)
        }
        abi::UPTIME => Ok(timer::milliseconds()),
        abi::TIME => firmware::time()
            .and_then(|time| time.seconds())
            .ok_or(Error::DeviceFailed),
        abi::SLEEP => {
            task::sleep(a);
            Ok(0)
        }
        abi::ALLOCATE => task::with_program(|program| program.allocate(a))?,
        abi::START => {
            let (mut name, mut argument) = ([0; 64], [0; program::MAX_ARGUMENT]);
            let name = read_text(a, b, &mut name)?;
            let argument = read_text(c, d, &mut argument)?;
            program::start(name, argument, Some(task::current_id()))
        }
        abi::WAIT => task::wait_for_program(a).map(Ending::to_code),
        abi::STOP => task::stop(a, Some(task::current_id())).map(|()| 0),
        abi::STORAGE_SIZE => disk::storage_size(),
        abi::STORAGE_READ => {
            let mut block = [0; BLOCK_SIZE];
            disk::read_storage(a, &mut block)?;
            write_memory(b, &block)?;
            Ok(0)
        }
        abi::STORAGE_WRITE => {
            let mut block = [0; BLOCK_SIZE];
            read_memory(b, &mut block)?;
            disk::write_storage(a, &block)?;
            Ok(0)
        }
        _ => Err(Error::UnknownCall),
    }
}

fn read_memory(address: u64, buffer: &mut [u8]) -> Result<(), Error> {
    task::with_program(|program| program.space.read_program(address, buffer))?
}

fn write_memory(address: u64, data: &[u8]) -> Result<(), Error> {
    task::with_program(|program| program.space.write_program(address, data))?
}

fn read_text(address: u64, length: u64, buffer: &mut [u8]) -> Result<&str, Error> {
    let length = usize::try_from(length).map_err(|_| Error::BadArgument)?;
    let buffer = buffer.get_mut(..length).ok_or(Error::BadArgument)?;
    read_memory(address, buffer)?;
    str::from_utf8(buffer).map_err(|_| Error::BadArgument)
}

/// Shows the start of a text, as much as fits in the buffer.
fn write(address: u64, length: u64) -> Result<u64, Error> {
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
    print!("{text}");
    Ok(text.len() as u64)
}

impl task::Program {
    /// Adds pages to a program, and returns the address of the first one.
    fn allocate(&mut self, pages: u64) -> Result<u64, Error> {
        let start = self.next_page;
        let end = pages
            .checked_mul(PAGE_SIZE as u64)
            .and_then(|size| start.checked_add(size))
            .filter(|&end| pages > 0 && end <= program::MEMORY_END)
            .ok_or(Error::BadArgument)?;
        let mut frames = crate::FRAMES.lock();
        if (frames.free_frames() as u64).saturating_sub(program::RESERVED_FRAMES) < pages {
            return Err(Error::OutOfMemory);
        }
        for page in (start..end).step_by(PAGE_SIZE) {
            self.space
                .add_program_page(page, crate::cpu::paging::Access::ReadWrite, &mut frames)
                .map_err(|_| Error::OutOfMemory)?;
            // Pages from a call that fails halfway are not used again.
            self.next_page = page + PAGE_SIZE as u64;
        }
        Ok(start)
    }
}

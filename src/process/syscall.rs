//! System calls: what programs can ask the kernel to do. See `abi.rs` for what
//! each of them means.
//!
//! Nothing that a program passes in can be trusted. The kernel looks up every
//! address in the program's own page tables, and never uses one directly.

use crate::abi::{self, BLOCK_SIZE, Ending, Error, FileInfo, Mouse, PAGE_SIZE, Transfer};
use crate::cpu::paging::Access;
use crate::cpu::{Frame, timer};
use crate::{
    FRAMES,
    boot::firmware,
    console::log,
    drivers::sound,
    input::{keyboard, mouse},
    network::{self, sockets},
    print,
    process::program,
    process::task,
    unofs::{self, Path},
};
use core::net::Ipv4Addr;

/// Handles the call that a frame describes, and puts the result in it.
pub fn handle(frame: &mut Frame) {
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
        abi::ALLOCATE => allocate(a),
        abi::RELEASE => release(a, b),
        abi::MEMORY => {
            let frames = FRAMES.lock();
            let count = match a {
                0 => frames.total_frames(),
                1 => frames.free_frames(),
                _ => return Err(Error::BadArgument),
            };
            Ok((count * PAGE_SIZE) as u64)
        }
        abi::START => {
            let (mut name, mut argument) = ([0; 64], [0; program::MAX_ARGUMENT]);
            let name = read_text(a, b, &mut name)?;
            let argument = read_text(c, d, &mut argument)?;
            program::start(name, argument, Some(task::current_id()))
        }
        abi::WAIT => task::wait_for_program(a).map(Ending::to_code),
        abi::STOP => task::stop(a, Some(task::current_id())).map(|()| 0),
        abi::READ_FILE => read_file(&read_transfer(a)?),
        abi::WRITE_FILE => {
            let transfer = read_transfer(a)?;
            let offset = (transfer.offset != abi::END).then_some(transfer.offset);
            write_file(&transfer, |path, length, source| {
                unofs::write(path, offset, length, source)
            })
        }
        abi::REPLACE_FILE => {
            let transfer = read_transfer(a)?;
            if transfer.offset != 0 {
                return Err(Error::BadArgument);
            }
            write_file(&transfer, unofs::replace)
        }
        abi::MAKE_FOLDER => unofs::make_folder(&read_path(a, b)?).map(|()| 0),
        abi::REMOVE => unofs::remove(&read_path(a, b)?).map(|()| 0),
        abi::MOVE => unofs::move_to(&read_path(a, b)?, &read_path(c, d)?).map(|()| 0),
        abi::DESCRIBE => {
            let entry = unofs::describe(&read_path(a, b)?)?;
            write_info(c, &entry)?;
            Ok(0)
        }
        abi::LIST => match unofs::list(&read_path(a, b)?, d)? {
            Some((next, entry)) => {
                write_info(c, &entry)?;
                Ok(next)
            }
            None => Ok(0),
        },
        abi::SET_FOLDER => {
            let path = read_path(a, b)?;
            if !unofs::describe(&path)?.is_folder() {
                return Err(Error::NotAFolder);
            }
            task::set_folder(path);
            Ok(0)
        }
        abi::GET_FOLDER => {
            let folder = task::folder();
            let path = folder.as_str().as_bytes();
            if b < path.len() as u64 {
                return Err(Error::BadArgument);
            }
            write_memory(a, path)?;
            Ok(path.len() as u64)
        }
        abi::SPACE => match (a, unofs::space()?) {
            (0, (total, _)) => Ok(total),
            (1, (_, free)) => Ok(free),
            _ => Err(Error::BadArgument),
        },
        abi::PLAY => play(a, b),
        abi::READ_MOUSE => read_mouse(a, b),
        abi::SCREEN_SIZE => {
            let (width, height) = mouse::screen_size();
            Ok(u64::from(width) << 16 | u64::from(height))
        }
        abi::PING => {
            let address = u32::try_from(a).map_err(|_| Error::BadArgument)?;
            network::ping(address.into(), b)
        }
        abi::LOOK_UP => {
            let mut name = [0; 256];
            network::look_up(read_text(a, b, &mut name)?).map(|address| address.to_bits().into())
        }
        abi::OWN_ADDRESS => network::own_address().map(|address| address.to_bits().into()),
        abi::CONNECT => {
            let address = u32::try_from(a).map_err(|_| Error::BadArgument)?;
            sockets::connect(address.into(), port(b)?, c)
        }
        abi::LISTEN => sockets::listen(port(a)?),
        abi::ACCEPT => sockets::accept(a, b),
        abi::SEND => {
            let mut buffer = [0; 4096];
            let data = &mut buffer[..c.min(4096) as usize];
            read_memory(b, data)?;
            sockets::send(a, data).map(|count| count as u64)
        }
        abi::RECEIVE => {
            let mut buffer = [0; 4096];
            let data = &mut buffer[..c.min(4096) as usize];
            let count = sockets::receive(a, data, d)?;
            write_memory(b, &data[..count])?;
            Ok(count as u64)
        }
        abi::CLOSE => sockets::close(a).map(|()| 0),
        abi::OTHER_END => sockets::other_end(a).map(place_to_code),
        abi::OPEN_PORT => sockets::open_port(port(a)?).map(|(id, port)| id << 16 | u64::from(port)),
        abi::SEND_MESSAGE => {
            let address = u32::try_from(b >> 16).map_err(|_| Error::BadArgument)?;
            let mut buffer = [0; abi::MAX_MESSAGE];
            let length = usize::try_from(d).map_err(|_| Error::BadArgument)?;
            let data = buffer.get_mut(..length).ok_or(Error::BadArgument)?;
            read_memory(c, data)?;
            sockets::send_message(a, (address.into(), b as u16), data).map(|()| 0)
        }
        abi::RECEIVE_MESSAGE => {
            let mut buffer = [0; abi::MAX_MESSAGE];
            let data = &mut buffer[..c.min(abi::MAX_MESSAGE as u64) as usize];
            let (count, address, port) = sockets::receive_message(a, data, d)?;
            write_memory(b, &data[..count])?;
            Ok((count as u64) << 48 | place_to_code((address, port)))
        }
        abi::VOLUME => {
            if a != abi::FOREVER {
                let volume = u8::try_from(a).map_err(|_| Error::BadArgument)?;
                sound::set_volume(volume)?;
            }
            sound::volume().map(u64::from).ok_or(Error::NoDevice)
        }
        _ => Err(Error::UnknownCall),
    }
}

fn port(number: u64) -> Result<u16, Error> {
    u16::try_from(number).map_err(|_| Error::BadArgument)
}

fn place_to_code((address, port): (Ipv4Addr, u16)) -> u64 {
    u64::from(address.to_bits()) << 16 | u64::from(port)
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

fn read_path(address: u64, length: u64) -> Result<Path, Error> {
    let mut buffer = [0; abi::MAX_PATH];
    task::folder().join(read_text(address, length, &mut buffer)?)
}

fn read_transfer(address: u64) -> Result<Transfer, Error> {
    let mut data = [0; size_of::<Transfer>()];
    read_memory(address, &mut data)?;
    let (fields, _) = data.as_chunks();
    let [path, path_length, offset, data, length] =
        core::array::from_fn(|i| u64::from_le_bytes(fields[i]));
    // Adding offsets to it must not start over at zero.
    data.checked_add(length).ok_or(Error::BadAddress)?;
    Ok(Transfer {
        path: [path, path_length],
        offset,
        data: [data, length],
    })
}

fn read_file(transfer: &Transfer) -> Result<u64, Error> {
    let path = read_path(transfer.path[0], transfer.path[1])?;
    let [address, length] = transfer.data;
    let mut buffer = [0; BLOCK_SIZE];
    let mut done = 0;
    loop {
        let offset = transfer.offset.saturating_add(done);
        // Going on at the start of a block means reading each of them once.
        let whole = BLOCK_SIZE as u64 - offset % BLOCK_SIZE as u64;
        let part = &mut buffer[..whole.min(length - done) as usize];
        let count = unofs::read(&path, offset, part)?;
        write_memory(address + done, &part[..count])?;
        done += count as u64;
        if count == 0 || done == length || task::is_stopping() {
            return Ok(done);
        }
    }
}

fn write_file(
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

fn write_info(address: u64, entry: &unofs::Entry) -> Result<(), Error> {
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

fn play(address: u64, count: u64) -> Result<u64, Error> {
    const SIZE: u64 = size_of::<sound::Sample>() as u64;

    let size = count.checked_mul(SIZE).ok_or(Error::BadArgument)?;
    address.checked_add(size).ok_or(Error::BadAddress)?;
    let mut data = [0; 512 * SIZE as usize];
    let mut samples = [[0; 2]; 512];
    let mut done = 0;
    while done < size {
        let part = &mut data[..(size - done).min(512 * SIZE) as usize];
        read_memory(address + done, part)?;
        let sides = part
            .as_chunks()
            .0
            .iter()
            .map(|&side| i16::from_le_bytes(side));
        samples
            .as_flattened_mut()
            .iter_mut()
            .zip(sides)
            .for_each(|(to, from)| *to = from);
        sound::play(&samples[..part.len() / SIZE as usize])?;
        done += part.len() as u64;
    }
    Ok(count)
}

fn read_mouse(known: u64, timeout: u64) -> Result<u64, Error> {
    let state = || {
        let state = mouse::state();
        let mouse::State {
            x,
            y,
            buttons,
            wheel,
            presses,
        } = state;
        Mouse {
            x,
            y,
            buttons,
            wheel,
            presses,
        }
        .to_code()
    };
    let until = (timeout != abi::FOREVER).then(|| timer::milliseconds().saturating_add(timeout));
    // Like the keyboard, it belongs to one program at a time.
    if task::wait_for(until, || task::has_focus() && state() != known) {
        Ok(state())
    } else {
        Err(Error::TimedOut)
    }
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

/// How many pages to add or remove before others get a turn.
const PAGES_AT_ONCE: u64 = 256;

/// Adds pages to the program, and returns the address of the first one.
fn allocate(pages: u64) -> Result<u64, Error> {
    let size = pages
        .checked_mul(PAGE_SIZE as u64)
        .filter(|&size| size > 0)
        .ok_or(Error::BadArgument)?;
    let start = task::with_program(|program| {
        let start = program.next_page;
        let end = start
            .checked_add(size)
            .filter(|&end| end <= program::MEMORY_END)
            .ok_or(Error::BadArgument)?;
        let free = FRAMES.lock().free_frames() as u64;
        if free.saturating_sub(program::RESERVED_FRAMES) < pages {
            return Err(Error::OutOfMemory);
        }
        program.next_page = end;
        Ok(start)
    })??;

    let mut done = 0;
    while done < pages {
        let count = PAGES_AT_ONCE.min(pages - done);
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
            }
            Ok(())
        })?;
        done += count;
        task::give_way();
        let is_stopping = task::is_stopping();
        if result.is_err() || is_stopping {
            // The last pages may not be there.
            let _ = remove_pages(start, done);
            result?;
            return Err(Error::Stopping);
        }
    }
    Ok(start)
}

/// Gives back what `allocate` added.
fn release(address: u64, pages: u64) -> Result<u64, Error> {
    let size = pages
        .checked_mul(PAGE_SIZE as u64)
        .filter(|&size| size > 0 && address.is_multiple_of(PAGE_SIZE as u64))
        .ok_or(Error::BadArgument)?;
    task::with_program(|program| {
        // The rest of a program's memory always stays.
        address
            .checked_add(size)
            .filter(|&end| address >= program::MEMORY && end <= program.next_page)
            .ok_or(Error::BadAddress)
    })??;
    remove_pages(address, pages)?;
    Ok(0)
}

fn remove_pages(address: u64, pages: u64) -> Result<(), Error> {
    let mut done = 0;
    while done < pages {
        let count = PAGES_AT_ONCE.min(pages - done);
        task::with_program(|program| {
            let mut frames = FRAMES.lock();
            for page in done..done + count {
                let address = address + page * PAGE_SIZE as u64;
                program
                    .space
                    .remove_program_page(address, &mut frames)
                    .map_err(|_| Error::BadAddress)?;
            }
            Ok(())
        })??;
        done += count;
        task::give_way();
    }
    // The addresses can be used again if nothing comes after them.
    task::with_program(|program| {
        if address + pages * PAGE_SIZE as u64 == program.next_page {
            program.next_page = address;
        }
    })
}

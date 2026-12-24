//! System calls: what programs can ask the kernel to do. See `abi.rs` for what
//! each of them means.
//!
//! Nothing that a program passes in can be trusted. The kernel looks up every
//! address in the program's own page tables, and never uses one directly.

use crate::abi::{
    self, BLOCK_SIZE, Ending, Error, FileInfo, Mouse, PAGE_SIZE, Picture, Source, StartInfo,
    Transfer,
};
use crate::clock;
use crate::cpu::paging::{Access, PROGRAMS};
use crate::cpu::processors;
use crate::cpu::{Frame, timer};
use crate::memory::frames::Frame as MemoryFrame;
use crate::process::program::Growth;
use crate::process::{sharing, system};
use crate::users::{User, guard, limits, sudo};
use crate::util::random;
use crate::{
    FRAMES,
    console::log,
    drivers::sound,
    files,
    input::{keyboard, layouts, mouse},
    install,
    network::{self, sockets},
    print,
    process::program,
    process::task,
    unofs::{self, Path},
};
use core::net::Ipv4Addr;

#[path = "syscall/for_users.rs"]
mod for_users;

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
            if let Some(terminal) = terminal() {
                let until = until(a).unwrap_or(u64::MAX);
                return sockets::read_from_terminal(terminal, until).map(u64::from);
            }
            keyboard::read_key(until(a))
                .map(|key| key.character().into())
                .ok_or(Error::TimedOut)
        }
        abi::CLEAR => {
            if let Some(terminal) = terminal() {
                // The character for a new page.
                return sockets::write_to_terminal(terminal, b"\x0C").map(|()| 0);
            }
            log::leave_screen(task::current_id());
            log::clear_screen();
            Ok(0)
        }
        abi::UPTIME => Ok(timer::milliseconds()),
        abi::TIME => clock::seconds().ok_or(Error::DeviceFailed),
        abi::SLEEP => {
            task::sleep(a);
            Ok(0)
        }
        abi::ALLOCATE => allocate(a),
        abi::RELEASE => release(a, b),
        abi::PROTECT => protect(a, b, c),
        abi::TURN_OFF => {
            check_in_charge()?;
            Err(system::turn_off(a))
        }
        abi::NEXT_TASK => {
            let info = system::next_task(a).ok_or(Error::NotFound)?;
            // SAFETY: there are no gaps between the fields.
            unsafe { write_struct(b, &info) }
        }
        abi::PROGRAM_NAME => {
            let name = system::program_name(a)?;
            let name = name.as_str().as_bytes();
            if (c as usize) < name.len() {
                return Err(Error::BadArgument);
            }
            write_memory(b, name)?;
            Ok(name.len() as u64)
        }
        abi::WIFI => {
            let info = system::wifi(a)?;
            // SAFETY: there are no gaps between the fields.
            unsafe { write_struct(b, &info) }
        }
        abi::JOIN_WIFI => {
            check_signed_in()?;
            limits::check(abi::limits::NETWORK)?;
            let mut name = [0; 32];
            let name = name.get_mut(..b as usize).ok_or(Error::BadName)?;
            read_memory(a, name)?;
            let password = &mut [0; 64];
            system::join_wifi(name, read_text(c, d, password)?).map(|()| 0)
        }
        abi::CHANGE_WIFI => match a {
            _ if check_signed_in().is_err() => Err(Error::NotAllowed),
            _ if limits::check(abi::limits::NETWORK).is_err() => Err(Error::NotAllowed),
            0 => {
                system::leave_wifi();
                Ok(0)
            }
            1 => system::remember_wifi().map(|()| 0),
            2 => {
                let mut name = [0; 32];
                let name = name.get_mut(..c as usize).ok_or(Error::BadName)?;
                read_memory(b, name)?;
                system::forget_wifi(name).map(|()| 0)
            }
            _ => Err(Error::BadArgument),
        },
        abi::POWER => {
            // SAFETY: there are no gaps between the fields.
            unsafe { write_struct(a, &crate::power::state()) }
        }
        abi::REST => {
            check_in_charge()?;
            crate::power::rest::start();
            task::give_way();
            Ok(0)
        }
        abi::LAYOUT_NAME => {
            let layout = usize::try_from(a).ok().and_then(|a| layouts::ALL.get(a));
            let name = layout.ok_or(Error::NotFound)?.name.as_bytes();
            if c < name.len() as u64 {
                return Err(Error::BadArgument);
            }
            write_memory(b, name).map(|()| name.len() as u64)
        }
        abi::LAYOUT => match a {
            0 => Ok(keyboard::layout() as u64),
            1 => {
                check_signed_in()?;
                keyboard::set_layout(b as usize).map(|()| 0)
            }
            _ => Err(Error::BadArgument),
        },
        abi::INSTALL_PLACE => {
            let place = install::describe(a as usize)?.ok_or(Error::NoDevice)?;
            // SAFETY: there are no gaps between the fields.
            unsafe { write_struct(b, &place) }
        }
        abi::INSTALL => match b {
            _ if task::user() != User::ROOT => Err(Error::NotAllowed),
            0 | 1 => install::install(a, b == 1).map(|()| 0),
            _ => Err(Error::BadArgument),
        },
        abi::CLOCK_SHIFT => {
            let most = i64::from(abi::MOST_CLOCK_SHIFT);
            match a {
                0 => Ok((i64::from(clock::shift()) + most) as u64),
                1 => {
                    check_signed_in()?;
                    let minutes = i64::try_from(b).ok().and_then(|b| b.checked_sub(most));
                    let minutes = minutes.and_then(|minutes| i32::try_from(minutes).ok());
                    clock::set_shift(minutes.ok_or(Error::BadArgument)?).map(|()| 0)
                }
                _ => Err(Error::BadArgument),
            }
        }
        abi::TAKE_STOP => task::with_program(|program| program.takes_stop = a == 1).map(|()| 0),
        abi::PROCESSORS => Ok(processors::count() as u64),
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
            let (mut name, mut argument) = ([0; abi::MAX_PATH], [0; program::MAX_ARGUMENT]);
            let name = read_text(a, b, &mut name)?;
            let argument = read_text(c, d, &mut argument)?;
            program::start(name, argument, Some(task::current_id()), None)
        }
        abi::START_IN => start_in(a),
        abi::STOP_IN => {
            let terminal = sockets::other_channel_end(a)?;
            task::stop_in_terminal(terminal, b == 1).map(|()| 0)
        }
        abi::START_THREAD => {
            let is_right = |address| address == 0 || PROGRAMS.contains(&address);
            if !(is_right(a) && is_right(b) && is_right(d)) {
                return Err(Error::BadAddress);
            }
            task::add_thread(a, b, c, d)
        }
        abi::END_THREAD => {
            if task::is_leader() {
                task::finish(Ending::Exited(0));
            }
            if a != 0 {
                write_memory(a, &1u32.to_le_bytes())?;
                task::wake(number_place(a)?, u64::MAX);
            }
            task::end_thread()
        }
        abi::WAIT_ON => {
            let mut number = [0; 4];
            let place = number_place(a)?;
            read_memory(a, &mut number)?;
            if u64::from(u32::from_le_bytes(number)) != b || task::wait_on(place, until(c)) {
                Ok(0)
            } else if task::is_stopping() {
                Err(Error::Stopping)
            } else {
                Err(Error::TimedOut)
            }
        }
        abi::WAKE => Ok(task::wake(number_place(a)?, b)),
        abi::SET_THREAD_POINTER => {
            if a != 0 && !PROGRAMS.contains(&a) {
                return Err(Error::BadAddress);
            }
            task::set_thread_pointer(a);
            Ok(0)
        }
        abi::RANDOM => fill_with_random(a, b),
        abi::SHARE => {
            // Without this, nobody would ever get to know the number.
            write_memory(b, &[0; 8])?;
            let (address, secret) = sharing::share(a)?;
            write_memory(b, &secret.to_le_bytes())?;
            Ok(address)
        }
        abi::ATTACH => {
            write_memory(b, &[0; 8])?;
            let (address, pages) = sharing::attach(a)?;
            write_memory(b, &pages.to_le_bytes())?;
            Ok(address)
        }
        abi::DETACH => sharing::detach(a).map(|()| 0),
        abi::MAKE_CHANNEL => sockets::make_channel().map(|(first, second)| {
            assert_eq!(second, first + 1);
            first
        }),
        abi::OFFER => sockets::offer(read_text(a, b, &mut [0; 64])?),
        abi::JOIN => sockets::join(read_text(a, b, &mut [0; 64])?),
        abi::WAIT_ANY => wait_any(a, b, c),
        abi::DRAW => draw(a),
        abi::READ_EVENT => {
            if terminal().is_some() {
                return Err(Error::NoDevice);
            }
            task::with_program(|program| program.wants_events = true)?;
            match keyboard::read_event(until(a)) {
                Some(event) => Ok(event.to_code()),
                None => Err(Error::TimedOut),
            }
        }
        abi::WAIT => task::wait_for_program(a).map(Ending::to_code),
        abi::STOP => task::stop_other(a).map(|()| 0),
        abi::READ_FILE => read_file(&read_transfer(a)?),
        abi::WRITE_FILE => {
            let transfer = read_transfer(a)?;
            let offset = (transfer.offset != abi::END).then_some(transfer.offset);
            write_file(&transfer, |path, length, source| {
                files::write(path, offset, length, source)
            })
        }
        abi::REPLACE_FILE => {
            let transfer = read_transfer(a)?;
            if transfer.offset != 0 {
                return Err(Error::BadArgument);
            }
            write_file(&transfer, files::replace)
        }
        abi::MAKE_FOLDER => files::make_folder(&read_path(a, b)?).map(|()| 0),
        abi::REMOVE => files::remove(&read_path(a, b)?).map(|()| 0),
        abi::MOVE => files::move_to(&read_path(a, b)?, &read_path(c, d)?).map(|()| 0),
        abi::DESCRIBE => {
            let entry = files::describe(&read_path(a, b)?)?;
            write_info(c, &entry)?;
            Ok(0)
        }
        abi::LIST => match files::list(&read_path(a, b)?, d)? {
            Some((next, entry)) => {
                write_info(c, &entry)?;
                Ok(next)
            }
            None => Ok(0),
        },
        abi::SET_FOLDER => {
            let path = read_path(a, b)?;
            if !files::describe(&path)?.is_folder() {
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
        abi::SPACE => match (a, files::space(&read_path(b, c)?)?) {
            (0, (total, _)) => Ok(total),
            (1, (_, free)) => Ok(free),
            _ => Err(Error::BadArgument),
        },
        abi::PLAY => limits::check(abi::limits::SOUND).and_then(|()| play(a, b)),
        abi::READ_MOUSE => read_mouse(a, b),
        abi::SCREEN_SIZE => {
            let (width, height) = mouse::screen_size();
            Ok(u64::from(width) << 16 | u64::from(height))
        }
        abi::PING => {
            limits::check(abi::limits::NETWORK)?;
            let address = u32::try_from(a).map_err(|_| Error::BadArgument)?;
            network::ping(address.into(), b)
        }
        abi::LOOK_UP => {
            limits::check(abi::limits::NETWORK)?;
            let mut name = [0; 256];
            network::look_up(read_text(a, b, &mut name)?).map(|address| address.to_bits().into())
        }
        abi::OWN_ADDRESS => network::own_address().map(|address| address.to_bits().into()),
        abi::CONNECT => {
            limits::check(abi::limits::NETWORK)?;
            let address = u32::try_from(a).map_err(|_| Error::BadArgument)?;
            sockets::connect(address.into(), port(b)?, c)
        }
        abi::LISTEN => {
            limits::check(abi::limits::NETWORK)?;
            sockets::listen(port(a)?)
        }
        abi::ACCEPT => sockets::accept(a, b),
        abi::SEND => {
            let mut buffer = [0; 4096];
            let data = &mut buffer[..c.min(4096) as usize];
            if d == 1 && c > 4096 {
                return Err(Error::BadArgument);
            }
            read_memory(b, data)?;
            if d == 1 {
                return sockets::send_now(a, data).map(|()| c);
            }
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
        abi::OPEN_PORT => {
            limits::check(abi::limits::NETWORK)?;
            sockets::open_port(port(a)?).map(|(id, port)| id << 16 | u64::from(port))
        }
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
                check_signed_in()?;
                limits::check(abi::limits::SOUND)?;
                let volume = u8::try_from(a).map_err(|_| Error::BadArgument)?;
                sound::set_volume(volume)?;
            }
            sound::volume().map(u64::from).ok_or(Error::NoDevice)
        }
        _ => for_users::call(number, [a, b, c, d]),
    }
}

/// Fails for a program that works for nobody, unless it has the screen.
fn check_signed_in() -> Result<(), Error> {
    let may = task::user() != User::NOBODY || task::has_focus();
    may.then_some(()).ok_or(Error::NotAllowed)
}

/// Fails unless the program has root or the screen. What it does there, the person
/// can see.
fn check_in_charge() -> Result<(), Error> {
    let may = task::user() == User::ROOT || task::has_focus();
    may.then_some(()).ok_or(Error::NotAllowed)
}

/// When to give up, for a number of milliseconds that a program wants to wait.
fn until(timeout: u64) -> Option<u64> {
    (timeout != abi::FOREVER).then(|| timer::milliseconds().saturating_add(timeout))
}

/// The channel that the running program uses instead of the screen, if any.
fn terminal() -> Option<u64> {
    task::with_program(|program| program.terminal).ok()?
}

/// Where in physical memory a 32-bit number of the program is. That is the same
/// for all programs that share it.
fn number_place(address: u64) -> Result<u64, Error> {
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

fn port(number: u64) -> Result<u16, Error> {
    u16::try_from(number).map_err(|_| Error::BadArgument)
}

fn place_to_code((address, port): (Ipv4Addr, u16)) -> u64 {
    u64::from(address.to_bits()) << 16 | u64::from(port)
}

fn read_memory(address: u64, buffer: &mut [u8]) -> Result<(), Error> {
    program::add_stack(address, buffer.len() as u64);
    task::with_program(|program| program.space.read_program(address, buffer))?
}

fn write_memory(address: u64, data: &[u8]) -> Result<(), Error> {
    program::add_stack(address, data.len() as u64);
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

/// # Safety
/// The type must not have gaps between its fields, which could have something in
/// them that is not for programs.
unsafe fn write_struct<T: Copy>(address: u64, value: &T) -> Result<u64, Error> {
    // SAFETY: these are all of its bytes, and the caller promises that they have
    // values.
    let bytes = unsafe {
        core::slice::from_raw_parts(core::ptr::from_ref(value).cast::<u8>(), size_of::<T>())
    };
    write_memory(address, bytes).map(|()| 0)
}

/// Reads numbers with 64 bits.
fn read_fields<const N: usize>(address: u64) -> Result<[u64; N], Error> {
    let mut data = [[0; 8]; N];
    read_memory(address, data.as_flattened_mut())?;
    Ok(data.map(u64::from_le_bytes))
}

fn start_in(address: u64) -> Result<u64, Error> {
    const FIELDS: usize = size_of::<StartInfo>() / 8;

    let [name, name_length, argument, argument_length, terminal] = read_fields::<FIELDS>(address)?;
    let (mut name_buffer, mut buffer) = ([0; abi::MAX_PATH], [0; program::MAX_ARGUMENT]);
    let name = read_text(name, name_length, &mut name_buffer)?;
    let argument = read_text(argument, argument_length, &mut buffer)?;
    if !sockets::is_channel(terminal) {
        return Err(Error::BadArgument);
    }
    let id = program::start(name, argument, Some(task::current_id()), Some(terminal))?;
    sockets::give(terminal, id);
    Ok(id)
}

fn fill_with_random(address: u64, length: u64) -> Result<u64, Error> {
    address.checked_add(length).ok_or(Error::BadAddress)?;
    let mut buffer = [0; 1024];
    let mut done = 0;
    while done < length {
        let part = &mut buffer[..(length - done).min(1024) as usize];
        random::fill(part);
        write_memory(address + done, part)?;
        done += part.len() as u64;
        if task::is_stopping() {
            return Err(Error::Stopping);
        }
        processors::share_kernel();
    }
    Ok(0)
}

fn wait_any(address: u64, count: u64, timeout: u64) -> Result<u64, Error> {
    const MOST: usize = 256;
    const SIZE: usize = size_of::<Source>();

    let count = usize::try_from(count)
        .ok()
        .filter(|&count| count <= MOST)
        .ok_or(Error::BadArgument)?;
    let mut data = [[0; SIZE]; MOST];
    let data = &mut data[..count];
    read_memory(address, data.as_flattened_mut())?;
    let is_ready = |source: &[u8; SIZE]| {
        let [kind, value] = [0, 8].map(|offset| {
            let bytes = core::array::from_fn(|i| source[offset + i]);
            u64::from_le_bytes(bytes)
        });
        match kind {
            Source::NOTHING => Ok(false),
            Source::KEYS => Ok(match terminal() {
                Some(terminal) => sockets::has_terminal_input(terminal),
                None => keyboard::has_events(),
            }),
            Source::MOUSE => Ok(task::has_focus() && mouse_code(mouse::state()) != value),
            Source::CONNECTION => sockets::is_ready(value),
            Source::PROGRAM => task::has_ended(value),
            Source::QUESTION => guard::check().map(|()| sudo::open_id() != value),
            _ => Err(Error::BadArgument),
        }
    };
    let mut result = Ok(None);
    task::wait_for(until(timeout), || {
        for (place, source) in data.iter().enumerate() {
            match is_ready(source) {
                Ok(false) => {}
                Ok(true) => {
                    result = Ok(Some(place as u64));
                    return true;
                }
                Err(error) => {
                    result = Err(error);
                    return true;
                }
            }
        }
        false
    });
    result?.ok_or(if task::is_stopping() {
        Error::Stopping
    } else {
        Error::TimedOut
    })
}

fn draw(address: u64) -> Result<u64, Error> {
    const FIELDS: usize = size_of::<Picture>() / 8;
    const { assert!(size_of::<Picture>() == 32) };

    if terminal().is_some() || !task::has_focus() {
        return Err(Error::AlreadyInUse);
    }
    let [pixels, first, second, third] = read_fields::<FIELDS>(address)?;
    let halves = |field: u64| [field as u32 as usize, (field >> 32) as usize];
    let ([stride, width], [height, x], [y, _]) = (halves(first), halves(second), halves(third));
    if !pixels.is_multiple_of(4) || width > stride {
        return Err(Error::BadArgument);
    }
    let (screen_width, screen_height) = mouse::screen_size();
    let width = width.min(usize::from(screen_width).saturating_sub(x));
    let height = height.min(usize::from(screen_height).saturating_sub(y));
    let me = task::current_id();
    let mut buffer = [0u32; 1024];
    for row in 0..height {
        let start = (row * stride) as u64 * 4;
        let start = pixels.checked_add(start).ok_or(Error::BadAddress)?;
        for done in (0..width).step_by(buffer.len()) {
            let part = &mut buffer[..(width - done).min(1024)];
            // SAFETY: every number is a valid pixel, and these are as many bytes.
            let bytes = unsafe {
                core::slice::from_raw_parts_mut(part.as_mut_ptr().cast::<u8>(), part.len() * 4)
            };
            let from = start.checked_add(done as u64 * 4);
            read_memory(from.ok_or(Error::BadAddress)?, bytes)?;
            if !log::draw_row(me, x + done, y + row, part) {
                return Err(Error::NoDevice);
            }
        }
        // Large pictures take a while, and nobody has to wait for all of it.
        if row % 16 == 15 {
            processors::share_kernel();
        }
    }
    crate::cpu::flush_writes();
    Ok(0)
}

fn read_transfer(address: u64) -> Result<Transfer, Error> {
    let [path, path_length, offset, data, length] = read_fields(address)?;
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
        let count = files::read(&path, offset, part)?;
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

fn mouse_code(state: mouse::State) -> u64 {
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
}

fn read_mouse(known: u64, timeout: u64) -> Result<u64, Error> {
    // Like the keyboard, it belongs to one program at a time.
    let has_changed = || task::has_focus() && mouse_code(mouse::state()) != known;
    if task::wait_for(until(timeout), has_changed) {
        let known = Mouse::from_code(known);
        Ok(mouse_code(mouse::after(mouse::State {
            x: known.x,
            y: known.y,
            buttons: known.buttons,
            wheel: known.wheel,
            presses: known.presses,
        })))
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
    match terminal() {
        Some(terminal) => sockets::write_to_terminal(terminal, text.as_bytes())?,
        None => print!("{text}"),
    }
    Ok(text.len() as u64)
}

/// How many pages to add or remove before others get a turn.
const PAGES_AT_ONCE: u64 = 256;

/// Adds pages to the program, and returns the address of the first one.
fn allocate(pages: u64) -> Result<u64, Error> {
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
fn check_owned(address: u64, pages: u64) -> Result<(), Error> {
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
fn release(address: u64, pages: u64) -> Result<u64, Error> {
    check_owned(address, pages)?;
    remove_pages(address, pages)?;
    Ok(0)
}

fn protect(address: u64, pages: u64, access: u64) -> Result<u64, Error> {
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

fn remove_pages(address: u64, pages: u64) -> Result<(), Error> {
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

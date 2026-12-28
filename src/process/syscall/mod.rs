//! System calls: what programs can ask the kernel to do. See `abi.rs` for what
//! each of them means.
//!
//! Nothing that a program passes in can be trusted. The kernel looks up every
//! address in the program's own page tables, and never uses one directly.

mod data;
mod devices;
mod memory;
mod transfer;
use data::{
    number_place, place_to_code, port, read_fields, read_memory, read_path, read_text,
    write_memory, write_struct,
};
use devices::{draw, mouse_code, play, read_mouse};
use memory::{allocate, protect, release};
use transfer::{read_file, read_transfer, write, write_file, write_info};

use crate::abi::{self, Ending, Error, PAGE_SIZE, Source, StartInfo};
use crate::clock;
use crate::cpu::paging::PROGRAMS;
use crate::cpu::processors;
use crate::cpu::{Frame, timer};
use crate::process::{letters, sharing, system};
use crate::storage::{files, install};
use crate::users::{User, guard, limits, sudo};
use crate::util::random;
use crate::{
    FRAMES,
    console::log,
    drivers::sound,
    input::{
        keyboard,
        layouts::{self, Choice},
        mouse,
    },
    network::{self, sockets},
    power,
    process::program,
    process::task,
};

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
            unsafe { write_struct(a, &power::state()) }
        }
        abi::BATTERY => {
            let info = power::battery::get(a).ok_or(Error::NotFound)?;
            // SAFETY: there are no gaps between the fields.
            unsafe { write_struct(b, &info) }
        }
        abi::POWER_HISTORY => {
            let count = usize::try_from(b).map_err(|_| Error::BadArgument)?;
            let samples = (0..count).map_while(power::history::get);
            let mut place = 0;
            for sample in samples {
                let bytes = [sample.percent, sample.is_plugged_in];
                write_memory(a.checked_add(place).ok_or(Error::BadAddress)?, &bytes)?;
                place += bytes.len() as u64;
            }
            Ok(place / 2)
        }
        abi::POWER_SAVER => match a {
            0 => Ok(power::saver::choice().to_code()),
            1 => {
                check_signed_in()?;
                let choice = abi::PowerSaver::from_code(b).ok_or(Error::BadArgument)?;
                power::saver::choose(choice).map(|()| 0)
            }
            _ => Err(Error::BadArgument),
        },
        abi::REST => {
            check_in_charge()?;
            power::rest::start();
            task::give_way();
            Ok(0)
        }
        abi::LAYOUT_NAME => {
            let layout = usize::try_from(a).ok().and_then(|a| layouts::ALL.get(a));
            let layout = layout.ok_or(Error::NotFound)?;
            let name = if d == 1 { layout.id } else { layout.name }.as_bytes();
            if c < name.len() as u64 {
                return Err(Error::BadArgument);
            }
            write_memory(b, name).map(|()| name.len() as u64)
        }
        abi::LAYOUT => match a {
            0 => Ok(keyboard::layout() as u64),
            1 => {
                check_signed_in()?;
                let first = b as u32 as usize;
                let choice = keyboard::chosen_layouts();
                keyboard::choose_layouts(Choice { first, ..choice })?;
                keyboard::use_layout(Some(first)).map(|()| 0)
            }
            2 => {
                let Choice { first, second } = keyboard::chosen_layouts();
                let second = second.map_or(0, |second| second as u64 + 1);
                let several = u64::from(keyboard::chosen_layouts().is_several());
                Ok(first as u64 | second << 32 | several << 62)
            }
            3 => {
                check_signed_in()?;
                let choice = Choice {
                    first: b as u32 as usize,
                    second: ((b >> 32) as usize).checked_sub(1),
                };
                keyboard::choose_layouts(choice).map(|()| 0)
            }
            4 => {
                check_signed_in()?;
                keyboard::use_layout((b as usize).checked_sub(1)).map(|()| 0)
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
        abi::LETTERS => match a {
            0 => letters::size(),
            1 => letters::attach(),
            _ => Err(Error::BadArgument),
        },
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

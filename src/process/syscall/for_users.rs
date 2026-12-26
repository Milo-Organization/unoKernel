//! The system calls about users, permissions and sudo.

use super::{read_memory, read_path, read_text, write_memory, write_struct};
use crate::abi::{self, Error, MAX_ACCOUNT_NAME, MAX_PASSWORD, rights};
use crate::network::tunnel::{self, Tunnel};
use crate::process::{background, program, task};
use crate::storage::files;
use crate::users::{self, User, guard, limits, sudo};
use crate::util::text::Text;

const ROOT_BIT: u64 = 1 << 16;

pub fn call(number: u64, [a, b, c, d]: [u64; 4]) -> Result<u64, Error> {
    match number {
        abi::RIGHTS => {
            let entry = files::describe(&read_path(a, b)?)?;
            Ok(u64::from(entry.owner.0) | u64::from(entry.rights) << 16)
        }
        abi::SET_RIGHTS => {
            let owner = match c {
                abi::FOREVER => None,
                owner => Some(User::from_code(owner)?),
            };
            let rights = u8::try_from(d).ok();
            let rights = rights.filter(|&rights| rights <= rights::SHARED);
            let rights = rights.ok_or(Error::BadArgument)?;
            if owner == Some(User::NOBODY) {
                return Err(Error::BadArgument);
            }
            files::set_rights(&read_path(a, b)?, owner, rights).map(|()| 0)
        }
        abi::WHO => {
            let id = if a == 0 { task::current_id() } else { a };
            let (user, has_root, limits) = task::account_of(id).ok_or(Error::NotFound)?;
            let has_root = has_root || user == User::ROOT;
            let root = if has_root { ROOT_BIT } else { 0 };
            Ok(u64::from(limits) << 32 | root | u64::from(user.0))
        }
        abi::ACCOUNT => {
            let account = users::describe(a)?;
            // SAFETY: there are no gaps between the fields.
            unsafe { write_struct(b, &account) }
        }
        abi::SIGN_IN => {
            guard::check()?;
            let user = User::from_code(a)?;
            let password = &mut [0; MAX_PASSWORD];
            users::sign_in(user, read_text(b, c, password)?).map(|()| 0)
        }
        abi::CHANGE_ACCOUNT => {
            let text = &mut [0; MAX_PASSWORD];
            let user = users::change(a, b, read_text(c, d, text)?)?;
            Ok(user.0.into())
        }
        abi::DEVICE_NAME => {
            let mut name = [0; MAX_ACCOUNT_NAME];
            match a {
                0 => {
                    let name = users::device_name(&mut name).as_bytes();
                    if c < name.len() as u64 {
                        return Err(Error::BadArgument);
                    }
                    write_memory(b, name).map(|()| name.len() as u64)
                }
                1 => users::set_device_name(read_text(b, c, &mut name)?).map(|()| 0),
                _ => Err(Error::BadArgument),
            }
        }
        abi::GUARD => guard::start().map(|()| 0),
        abi::QUESTION => {
            guard::check()?;
            let question = sudo::question()?;
            // SAFETY: there are no gaps between the fields.
            unsafe { write_struct(a, &question) }
        }
        abi::ANSWER => {
            guard::check()?;
            let password = &mut [0; MAX_PASSWORD];
            sudo::answer(a, b == 1, read_text(c, d, password)?).map(|()| 0)
        }
        abi::OPEN_TUNNEL => {
            if task::user() != User::ROOT {
                return Err(Error::NotAllowed);
            }
            open_tunnel(a)
        }
        abi::KEEP_RUNNING => {
            let (mut name, mut argument) = ([0; abi::MAX_PATH], [0; program::MAX_ARGUMENT]);
            let name = read_text(a, b, &mut name)?;
            if c == 0 {
                return background::forget(name).map(|()| 0);
            }
            background::keep(name, read_text(c, d, &mut argument)?)
        }
        abi::SUDO => {
            let text = &mut [0; program::MAX_ARGUMENT];
            sudo::ask(None, read_text(a, b, text)?)?;
            task::set_root(true);
            Ok(0)
        }
        abi::START_SUDO => {
            let (name, text) = (&mut [0; abi::MAX_PATH], &mut [0; program::MAX_ARGUMENT]);
            let (name, argument) = (read_text(a, b, name)?, read_text(c, d, text)?);
            program::start_sudo(name, argument, Some(task::current_id()))
        }
        abi::LIMIT => {
            let limit = limits::describe(a)?;
            // SAFETY: there are no gaps between the fields.
            unsafe { write_struct(b, &limit) }
        }
        abi::SET_LIMIT => {
            let name = &mut [0; abi::MAX_PATH];
            let what = u32::try_from(c).map_err(|_| Error::BadArgument)?;
            let is_taken = match d {
                0 => false,
                1 => true,
                _ => return Err(Error::BadArgument),
            };
            limits::change(read_text(a, b, name)?, what, is_taken).map(|()| 0)
        }
        _ => Err(Error::UnknownCall),
    }
}

fn open_tunnel(address: u64) -> Result<u64, Error> {
    let mut numbers = [[0; 4]; 4];
    read_memory(address, numbers.as_flattened_mut())?;
    let [address_there, length, name_server, names_length] = numbers.map(u32::from_le_bytes);
    if !(1..=32).contains(&length) {
        return Err(Error::BadArgument);
    }
    let names = &mut [0; 64];
    let place = address + size_of_val(&numbers) as u64;
    let names = read_text(place, names_length.into(), names)?;
    tunnel::open(Tunnel {
        address: address_there.into(),
        mask: (u32::MAX << (32 - length)).into(),
        name_server: name_server.into(),
        names: Text::new(names.chars()),
    })
}

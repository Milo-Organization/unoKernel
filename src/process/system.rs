//! What programs can find out about the whole device, and do with it.

use crate::abi::{Error, TaskInfo, WifiInfo};
use crate::boot::firmware;
use crate::network::wifi::{self, Name, Network, Problem, Security, Step, Wanted, saved};
use crate::process::{program, task};
use crate::util::sync::SpinLock;
use crate::util::text::Text;

/// The network that a program joined last, for `remember`.
static JOINED: SpinLock<Option<Wanted>> = SpinLock::new(None);

/// Only returns if it does not work.
pub fn turn_off(how: u64) -> Error {
    match how {
        0 => firmware::power_off(),
        1 => firmware::restart(),
        _ => return Error::BadArgument,
    }
    Error::DeviceFailed
}

/// The task with the next higher number that has not ended. Those that have only wait
/// for someone to ask how it went.
pub fn next_task(after: u64) -> Option<TaskInfo> {
    let mut next = task::describe_next(Some(after))?;
    while next.has_ended {
        next = task::describe_next(Some(next.id))?;
    }
    let mut info = TaskInfo {
        id: next.id,
        used: next.used,
        memory: next.memory,
        threads: next.threads as u32,
        is_program: next.is_program.into(),
        is_running: next.processor.is_some().into(),
        user: next.account.0.into(),
        has_root: next.has_root.into(),
        name_length: 0,
        name: [0; 64],
    };
    info.name_length = copy(next.name.as_str().as_bytes(), &mut info.name);
    Some(info)
}

/// The name of one of the programs that came with the system.
pub fn program_name(place: u64) -> Result<Text, Error> {
    let place = usize::try_from(place).map_err(|_| Error::NotFound)?;
    program::names().nth(place).ok_or(Error::NotFound)
}

fn copy(from: &[u8], to: &mut [u8]) -> u32 {
    let length = from.len().min(to.len());
    to[..length].copy_from_slice(&from[..length]);
    length as u32
}

/// The network that this device is in for place zero, and then the ones in reach.
pub fn wifi(place: u64) -> Result<WifiInfo, Error> {
    let state = wifi::state().map_err(|_| Error::NoDevice)?;
    let describe = |network: Option<Network>| {
        let mut info = WifiInfo::EMPTY;
        if let Some(network) = network {
            info.name_length = copy(network.name.as_slice(), &mut info.name);
            info.signal = network.signal.into();
            info.channel = network.channel.into();
            info.security = match network.security {
                Security::None => WifiInfo::OPEN,
                Security::Password => WifiInfo::PASSWORD,
                Security::Unknown => WifiInfo::UNSUPPORTED,
            };
        }
        info
    };
    let Some(place) = place.checked_sub(1) else {
        let mut info = describe(state.network);
        info.state = match state.step {
            Step::Connected => WifiInfo::CONNECTED,
            _ if state.network.is_some() => WifiInfo::JOINING,
            _ => WifiInfo::NOT_CONNECTED,
        };
        info.problem = match state.problem {
            None => 0,
            Some(Problem::NotFound) => WifiInfo::NOT_FOUND,
            Some(Problem::Refused) => WifiInfo::REFUSED,
            Some(Problem::NoAnswer) => WifiInfo::NO_ANSWER,
            Some(Problem::WrongPassword) => WifiInfo::WRONG_PASSWORD,
            Some(Problem::Unsupported) => WifiInfo::OTHER_SECURITY,
        };
        return Ok(info);
    };
    let mut networks = state.networks.into_iter().flatten();
    let network = usize::try_from(place).ok().and_then(|n| networks.nth(n));
    network.map(|n| describe(Some(n))).ok_or(Error::NotFound)
}

/// Starts to join a network. Without a password, this uses the saved one, if there
/// is any.
pub fn join_wifi(name: &[u8], password: &str) -> Result<(), Error> {
    wifi::state().map_err(|_| Error::NoDevice)?;
    let name = Name::new(name).ok_or(Error::BadName)?;
    let known = saved::find(&name).filter(|_| password.is_empty());
    let network = known.or_else(|| Wanted::new(name.as_slice(), password));
    let network = network.ok_or(Error::BadArgument)?;
    *JOINED.lock() = Some(network);
    wifi::join(network);
    Ok(())
}

pub fn leave_wifi() {
    wifi::leave();
}

/// Saves the network that `join_wifi` got into.
pub fn remember_wifi() -> Result<(), Error> {
    let network = JOINED.lock().filter(|_| wifi::is_connected());
    saved::add(network.ok_or(Error::NoNetwork)?)
}

pub fn forget_wifi(name: &[u8]) -> Result<(), Error> {
    let name = Name::new(name).ok_or(Error::BadName)?;
    let was_saved = saved::forget(&name)?;
    wifi::use_saved();
    was_saved.then_some(()).ok_or(Error::NotFound)
}

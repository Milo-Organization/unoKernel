//! Things about the whole device.

pub use super::abi::{InstallPlace, PowerInfo, TaskInfo, WifiInfo};
use super::{Error, abi, call, call_with_text};

/// Turns the device off. Only returns if that does not work. Everything that is
/// not in a file yet is lost.
pub fn turn_off() -> Error {
    // SAFETY: this takes no addresses.
    let result = unsafe { call(abi::TURN_OFF, [0; 4]) };
    result.err().unwrap_or(Error::DeviceFailed)
}

/// The same, but the device starts again.
pub fn restart() -> Error {
    // SAFETY: as above.
    let result = unsafe { call(abi::TURN_OFF, [1, 0, 0, 0]) };
    result.err().unwrap_or(Error::DeviceFailed)
}

impl PowerInfo {
    /// Is one of the constants true?
    pub fn is(&self, state: u32) -> bool {
        self.state & state != 0
    }
}

/// The battery, the charger and the lid.
pub fn power() -> PowerInfo {
    let mut info = PowerInfo::default();
    // SAFETY: the kernel fills this in. If it cannot, there is no battery.
    let _ = unsafe { call(abi::POWER, [&raw mut info as u64, 0, 0, 0]) };
    info
}

/// The minutes between the clock of the device and `uno::time`.
pub fn clock_shift() -> Result<i32, Error> {
    // SAFETY: this takes no addresses.
    let shift = unsafe { call(abi::CLOCK_SHIFT, [0; 4]) }?;
    Ok(shift as i32 - abi::MOST_CLOCK_SHIFT)
}

/// Changes how far `uno::time` is from the clock of the device, at most by
/// `MOST_CLOCK_SHIFT` minutes. It is kept over restarts. After any error but
/// `BadArgument`, it still counts until the next one.
pub fn set_clock_shift(minutes: i32) -> Result<(), Error> {
    let shift = i64::from(minutes) + i64::from(abi::MOST_CLOCK_SHIFT);
    let shift = u64::try_from(shift).map_err(|_| Error::BadArgument)?;
    // SAFETY: this takes no addresses.
    unsafe { call(abi::CLOCK_SHIFT, [1, shift, 0, 0]) }.map(|_| ())
}

impl TaskInfo {
    pub fn name(&self) -> &str {
        let name = self.name.get(..self.name_length as usize);
        str::from_utf8(name.unwrap_or(&[])).unwrap_or("")
    }
}

/// Everything that is running, in the order that it started.
pub fn tasks() -> impl Iterator<Item = TaskInfo> {
    let mut last = 0;
    core::iter::from_fn(move || {
        let mut info = TaskInfo {
            id: 0,
            used: 0,
            memory: 0,
            threads: 0,
            is_program: 0,
            is_running: 0,
            user: 0,
            has_root: 0,
            name_length: 0,
            name: [0; 64],
        };
        // SAFETY: the kernel fills this in.
        unsafe { call(abi::NEXT_TASK, [last, &raw mut info as u64, 0, 0]) }.ok()?;
        last = info.id;
        Some(info)
    })
}

/// How many threads the processors can run at the same time.
pub fn processors() -> usize {
    // SAFETY: this takes no addresses.
    let count = unsafe { call(abi::PROCESSORS, [0; 4]) };
    count.map_or(1, |count| count as usize)
}

/// Tells a program to end. Users can do that with their own ones, unless those have
/// root, and root with all.
pub fn stop(id: u64) -> Result<(), Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::STOP, [id, 0, 0, 0]) }.map(|_| ())
}

/// Puts the name of a program that came with the system into a buffer. The first
/// one has place zero.
pub fn program_name(place: usize, buffer: &mut [u8; 64]) -> Option<&str> {
    let arguments = [place as u64, buffer.as_mut_ptr() as u64, 64, 0];
    // SAFETY: the buffer has this length.
    let length = unsafe { call(abi::PROGRAM_NAME, arguments) }.ok()?;
    str::from_utf8(buffer.get(..length as usize)?).ok()
}

/// Wi-Fi networks. The names can be any 32 bytes, but most are text.
pub mod wifi {
    pub use super::WifiInfo;
    use super::{Error, abi, call};

    impl WifiInfo {
        pub fn name_bytes(&self) -> &[u8] {
            self.name.get(..self.name_length as usize).unwrap_or(&[])
        }
    }

    fn describe(place: u64) -> Result<WifiInfo, Error> {
        let mut info = WifiInfo::EMPTY;
        // SAFETY: the kernel fills this in.
        unsafe { call(abi::WIFI, [place, &raw mut info as u64, 0, 0]) }?;
        Ok(info)
    }

    /// The network that the device is in or joins.
    pub fn current() -> Result<WifiInfo, Error> {
        describe(0)
    }

    /// All networks in reach, with the best one first.
    pub fn networks() -> impl Iterator<Item = WifiInfo> {
        (1..).map_while(|place| describe(place).ok())
    }

    /// Starts to join a network. Without a password, this uses the saved one, or
    /// none. Look at `current` until it is clear whether it worked.
    pub fn join(name: &[u8], password: &str) -> Result<(), Error> {
        let arguments = [
            name.as_ptr() as u64,
            name.len() as u64,
            password.as_ptr() as u64,
            password.len() as u64,
        ];
        // SAFETY: the kernel only reads these.
        unsafe { call(abi::JOIN_WIFI, arguments) }.map(|_| ())
    }

    fn change(action: u64, name: &[u8]) -> Result<(), Error> {
        let arguments = [action, name.as_ptr() as u64, name.len() as u64, 0];
        // SAFETY: as above.
        unsafe { call(abi::CHANGE_WIFI, arguments) }.map(|_| ())
    }

    pub fn leave() -> Result<(), Error> {
        change(0, &[])
    }

    /// Joins the current network by itself from now on.
    pub fn remember() -> Result<(), Error> {
        change(1, &[])
    }

    pub fn forget(name: &[u8]) -> Result<(), Error> {
        change(2, name)
    }
}

/// Lets the device rest, with a black screen, until someone presses a key or a
/// button, or opens the lid. No program runs in the meantime.
pub fn rest() -> Result<(), Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::REST, [0; 4]) }.map(|_| ())
}

/// The name of a keyboard layout.
#[derive(Clone, Copy, Debug)]
pub struct LayoutName {
    text: [u8; 64],
    length: usize,
}

impl LayoutName {
    pub fn as_str(&self) -> &str {
        let text = self.text.get(..self.length);
        str::from_utf8(text.unwrap_or(&[])).unwrap_or("")
    }
}

/// The names of the keyboard layouts, in the order of their numbers.
pub fn layouts() -> impl Iterator<Item = LayoutName> {
    (0..).map_while(|number| {
        let mut text = [0; 64];
        let place = [number, text.as_mut_ptr() as u64, text.len() as u64, 0];
        // SAFETY: the kernel only writes to the text, which stays there.
        let length = unsafe { call(abi::LAYOUT_NAME, place) }.ok()? as usize;
        Some(LayoutName { text, length })
    })
}

/// The number of the keyboard layout that is used.
pub fn layout() -> Result<usize, Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::LAYOUT, [0; 4]) }.map(|number| number as usize)
}

/// Changes what the keys type, also after a restart. If it cannot be saved, it
/// still counts until then, unless there is no layout with this number.
pub fn set_layout(number: usize) -> Result<(), Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::LAYOUT, [1, number as u64, 0, 0]) }.map(|_| ())
}

/// The built-in disks, and what installing the system there would do.
pub fn install_places() -> impl Iterator<Item = InstallPlace> {
    (0..8).filter_map(|number| {
        let mut place = InstallPlace::EMPTY;
        let address = &raw mut place as u64;
        // SAFETY: the kernel only writes to the place, which stays there.
        unsafe { call(abi::INSTALL_PLACE, [number, address, 0, 0]) }.ok()?;
        Some(place)
    })
}

/// Installs the system on the disk with this `id`, which can take a minute. If
/// `is_first`, the firmware starts it from now on without being asked. After
/// `Error::Refused`, all of it is there, but the firmware does not know that.
pub fn install(id: u64, is_first: bool) -> Result<(), Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::INSTALL, [id, is_first.into(), 0, 0]) }.map(|_| ())
}

/// Keeps a program running in the background, from now on and from each start of the
/// device. It works for root, and it has to be one that came with the system. This
/// takes root as well.
pub fn keep_running(name: &str, argument: &str) -> Result<(), Error> {
    let (name, length) = (name.as_ptr() as u64, name.len() as u64);
    let argument = (argument.as_ptr() as u64, argument.len() as u64);
    // SAFETY: the kernel only reads the texts.
    unsafe { call(abi::KEEP_RUNNING, [name, length, argument.0, argument.1]) }.map(|_| ())
}

/// Stops such a program, and does not start it with the device any more.
pub fn stop_keeping(name: &str) -> Result<(), Error> {
    call_with_text(abi::KEEP_RUNNING, name, 0, 0).map(|_| ())
}

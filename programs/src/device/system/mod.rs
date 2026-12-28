//! Things about the whole device.

pub mod wifi;

pub use crate::abi::{
    BatteryInfo, InstallPlace, POWER_SAMPLES, PowerInfo, PowerSample, PowerSaver, TaskInfo,
    WifiInfo,
};
use crate::{Error, abi, call, call_with_text};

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

/// The battery, the charger and the lid.
pub fn power() -> PowerInfo {
    let mut info = PowerInfo::default();
    // SAFETY: the kernel fills this in. If it cannot, there is no battery.
    let _ = unsafe { call(abi::POWER, [&raw mut info as u64, 0, 0, 0]) };
    info
}

/// The batteries of the device, one by one.
pub fn batteries() -> impl Iterator<Item = BatteryInfo> {
    (0..).map_while(|place| {
        let mut info = BatteryInfo::EMPTY;
        // SAFETY: the kernel only writes to the description, which stays there.
        unsafe { call(abi::BATTERY, [place, &raw mut info as u64, 0, 0]) }.ok()?;
        Some(info)
    })
}

/// How full the batteries were in the last day, or since the device started, with the
/// oldest first. There are `PowerSample::MINUTES` between two of them.
pub fn power_history(samples: &mut [PowerSample; POWER_SAMPLES]) -> &[PowerSample] {
    let place = [samples.as_mut_ptr() as u64, samples.len() as u64, 0, 0];
    // SAFETY: the kernel only writes to the samples, and any bytes make some.
    let count = unsafe { call(abi::POWER_HISTORY, place) }.unwrap_or(0);
    &samples[..samples.len().min(count as usize)]
}

/// When the device saves power. `power` tells whether it does that now.
pub fn power_saver() -> PowerSaver {
    // SAFETY: this takes no addresses.
    let code = unsafe { call(abi::POWER_SAVER, [0; 4]) };
    let saver = code.ok().and_then(PowerSaver::from_code);
    saver.unwrap_or(PowerSaver::DEFAULT)
}

/// Changes that, also after a restart. If it cannot be saved, it still counts until
/// then.
pub fn set_power_saver(saver: PowerSaver) -> Result<(), Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::POWER_SAVER, [1, saver.to_code(), 0, 0]) }.map(|_| ())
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
    (0..).map_while(|number| layout_text(number, 0))
}

/// A short name for a keyboard layout, such as "de".
pub fn short_layout_name(number: usize) -> Option<LayoutName> {
    layout_text(number as u64, 1)
}

fn layout_text(number: u64, kind: u64) -> Option<LayoutName> {
    let mut text = [0; 64];
    let place = [number, text.as_mut_ptr() as u64, text.len() as u64, kind];
    // SAFETY: the kernel only writes to the text, which stays there.
    let length = unsafe { call(abi::LAYOUT_NAME, place) }.ok()? as usize;
    Some(LayoutName { text, length })
}

/// The number of the keyboard layout that counts now.
pub fn layout() -> Result<usize, Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::LAYOUT, [0; 4]) }.map(|number| number as usize)
}

/// The one or two keyboard layouts that someone has chosen. Windows and Space go from
/// one to the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ChosenLayouts {
    pub first: usize,
    pub second: Option<usize>,
    /// Is there more than one to switch between? If none of the chosen ones has Latin
    /// letters, the layout with number zero takes part as well.
    pub is_several: bool,
}

pub fn chosen_layouts() -> Result<ChosenLayouts, Error> {
    // SAFETY: this takes no addresses.
    let both = unsafe { call(abi::LAYOUT, [2, 0, 0, 0]) }?;
    let second = (both >> 32 & 0x3FFF_FFFF) as usize;
    Ok(ChosenLayouts {
        first: both as u32 as usize,
        second: second.checked_sub(1),
        is_several: both >> 62 != 0,
    })
}

/// Changes them, also after a restart. If that cannot be saved, it still counts until
/// then, unless there is no layout with one of these numbers.
pub fn choose_layouts(first: usize, second: Option<usize>) -> Result<(), Error> {
    let second = second.map_or(0, |second| second as u64 + 1);
    let both = first as u64 | second << 32;
    // SAFETY: this takes no addresses.
    unsafe { call(abi::LAYOUT, [3, both, 0, 0]) }.map(|_| ())
}

/// Goes to one of the chosen layouts, or to the next one.
pub fn use_layout(number: Option<usize>) -> Result<(), Error> {
    let number = number.map_or(0, |number| number as u64 + 1);
    // SAFETY: this takes no addresses.
    unsafe { call(abi::LAYOUT, [4, number, 0, 0]) }.map(|_| ())
}

/// Changes the first one, and uses it. If it cannot be saved, it still counts until a
/// restart, unless there is no layout with this number.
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

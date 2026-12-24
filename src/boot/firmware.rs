//! The part of the firmware that keeps working while the kernel runs. It turns
//! the device off, restarts it, knows the time, and stores what to boot next.

use crate::boot::uefi::{Guid, Status, TableHeader};
use crate::cpu::paging;
use crate::util::calendar;
use crate::util::sync::BootCell;
use crate::util::text::Text;
use core::fmt;
use core::mem::offset_of;
use core::ptr;

#[repr(C)]
struct RuntimeServices {
    header: TableHeader,
    get_time: unsafe extern "efiapi" fn(time: *mut Time, capabilities: *mut u8) -> Status,
    _time_and_addresses: [usize; 5],
    get_variable: unsafe extern "efiapi" fn(
        name: *const u16,
        vendor: *const Guid,
        attributes: *mut u32,
        size: *mut usize,
        data: *mut u8,
    ) -> Status,
    _next_variable_name: usize,
    set_variable: unsafe extern "efiapi" fn(
        name: *const u16,
        vendor: *const Guid,
        attributes: u32,
        size: usize,
        data: *const u8,
    ) -> Status,
    _counter: usize,
    reset_system:
        unsafe extern "efiapi" fn(kind: u32, status: Status, size: usize, data: *const u8),
}

const _: () = {
    assert!(offset_of!(RuntimeServices, get_time) == 24);
    assert!(offset_of!(RuntimeServices, get_variable) == 72);
    assert!(offset_of!(RuntimeServices, set_variable) == 88);
    assert!(offset_of!(RuntimeServices, reset_system) == 104);
};

const SUCCESS: Status = 0;

/// The variables that the UEFI specification defines belong to this vendor.
pub(super) const GLOBAL: Guid = Guid(
    0x8be4_df61,
    0x93ca,
    0x11d2,
    [0xaa, 0x0d, 0x00, 0xe0, 0x98, 0x03, 0x2b, 0x8c],
);

/// Kept when the power is off, and available both to boot loaders and to us.
const KEPT: u32 = 0b111;

static SERVICES: BootCell<Option<u64>> = BootCell::new(None);

/// # Safety
/// Must be called once, before anything else here. `services` must be the
/// address of the firmware's runtime services.
pub unsafe fn init(services: Option<u64>) {
    // SAFETY: nothing has read this yet.
    unsafe { *SERVICES.get_mut() = services };
}

/// Calls the firmware, or returns nothing if it has no runtime services.
fn call<R>(service: impl FnOnce(&RuntimeServices) -> R) -> Option<R> {
    let services = (*SERVICES.get())?;
    // SAFETY: `init` was promised that this is the right address. The firmware
    // sees physical memory, and only we call it.
    Some(paging::in_firmware_space(|| {
        service(unsafe { &*(services as *const RuntimeServices) })
    }))
}

/// A date and time, as the firmware's clock has it.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Time {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    reserved1: u8,
    nanosecond: u32,
    time_zone: i16,
    daylight: u8,
    reserved2: u8,
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

impl Time {
    /// From seconds since the start of 1970.
    pub fn from_seconds(seconds: u64) -> Self {
        let (days, rest) = (seconds / 86400, seconds % 86400);
        let (year, month, day) = calendar::date_of(days);
        Self {
            year: year as u16,
            month: month as u8,
            day: day as u8,
            hour: (rest / 3600) as u8,
            minute: (rest / 60 % 60) as u8,
            second: (rest % 60) as u8,
            ..Self::default()
        }
    }

    /// The number of seconds since the start of 1970.
    pub fn seconds(&self) -> Option<u64> {
        let days = calendar::day_number(self.year.into(), self.month.into(), self.day.into())?;
        let (hour, minute) = (u64::from(self.hour), u64::from(self.minute));
        Some(((days * 24 + hour) * 60 + minute) * 60 + u64::from(self.second))
    }
}

pub fn time() -> Option<Time> {
    let mut time = Time::default();
    // SAFETY: the pointer is valid, and the second one may be null.
    let status = call(|s| unsafe { (s.get_time)(&mut time, ptr::null_mut()) })?;
    (status == SUCCESS).then_some(time)
}

/// The name of a variable, in the characters that UEFI uses.
pub(super) struct Name([u16; 24]);

impl Name {
    pub fn new(name: &str) -> Self {
        let mut units = [0; 24];
        // The last one stays zero, to mark the end.
        for (unit, character) in units[..23].iter_mut().zip(name.encode_utf16()) {
            *unit = character;
        }
        Self(units)
    }

    /// Boot entries are called `Boot` and four hexadecimal digits.
    pub fn of_entry(number: u16) -> Self {
        let mut name = Self::new("Boot");
        for i in 0..4 {
            let digit = u32::from(number >> (12 - 4 * i) & 0xF);
            let character = char::from_digit(digit, 16).unwrap_or('0');
            name.0[4 + i] = character.to_ascii_uppercase() as u16;
        }
        name
    }
}

/// Reads a variable, and returns the part of the buffer that it fills.
pub(super) fn get_variable<'a>(
    name: &Name,
    vendor: &Guid,
    buffer: &'a mut [u8],
) -> Option<&'a [u8]> {
    let mut size = buffer.len();
    // SAFETY: all pointers are valid, and `size` is the size of the buffer.
    let status = call(|s| unsafe {
        (s.get_variable)(
            name.0.as_ptr(),
            vendor,
            ptr::null_mut(),
            &mut size,
            buffer.as_mut_ptr(),
        )
    })?;
    if status == SUCCESS {
        buffer.get(..size)
    } else {
        None
    }
}

/// Is there a variable with this name, whatever its size is?
pub(super) fn exists(name: &Name, vendor: &Guid) -> bool {
    const NOT_FOUND: Status = 1 << 63 | 14;
    let mut size = 0;
    // SAFETY: with a size of zero, the firmware writes nothing to the buffer.
    let status = call(|s| unsafe {
        let nothing = ptr::NonNull::dangling().as_ptr();
        (s.get_variable)(name.0.as_ptr(), vendor, ptr::null_mut(), &mut size, nothing)
    });
    status != Some(NOT_FOUND)
}

/// Stores a variable, or removes it if there is no data.
pub(super) fn set_variable(name: &Name, vendor: &Guid, data: &[u8]) -> Result<(), &'static str> {
    // SAFETY: all pointers are valid, and the size is right.
    let status = call(|s| unsafe {
        (s.set_variable)(name.0.as_ptr(), vendor, KEPT, data.len(), data.as_ptr())
    });
    match status {
        Some(SUCCESS) => Ok(()),
        _ => Err("the firmware does not let us choose what to start"),
    }
}

fn get_number(name: &str) -> Option<u16> {
    let mut buffer = [0; 2];
    let bytes = get_variable(&Name::new(name), &GLOBAL, &mut buffer)?;
    Some(u16::from_le_bytes(bytes.try_into().ok()?))
}

fn get_flags(name: &str) -> u64 {
    let mut buffer = [0; 8];
    get_variable(&Name::new(name), &GLOBAL, &mut buffer)
        .and_then(|bytes| bytes.try_into().ok())
        .map_or(0, u64::from_le_bytes)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Kernel,
    Os,
    Recovery,
    Settings,
}

/// Something the firmware can start.
#[derive(Debug, PartialEq, Eq)]
struct Entry {
    name: Text,
    /// It is a program on a disk, not a whole device or part of the firmware.
    is_installed: bool,
}

impl Entry {
    fn is_recovery(&self) -> bool {
        let name = self.name.as_str().as_bytes();
        name.windows(8)
            .any(|part| part.eq_ignore_ascii_case(b"recovery"))
    }
}

/// Reads a boot entry. Returns nothing if it is turned off or damaged.
fn parse_entry(data: &[u8]) -> Option<Entry> {
    const ACTIVE: u32 = 1 << 0;
    const HIDDEN: u32 = 1 << 3;
    const CATEGORY: u32 = 0x1F00;

    let (attributes, rest) = data.split_first_chunk()?;
    let attributes = u32::from_le_bytes(*attributes);
    let (path_length, rest) = rest.split_first_chunk()?;
    let path_length = usize::from(u16::from_le_bytes(*path_length));
    if attributes & ACTIVE == 0 || attributes & (HIDDEN | CATEGORY) != 0 {
        return None;
    }

    let units = rest
        .as_chunks()
        .0
        .iter()
        .map(|&unit| u16::from_le_bytes(unit));
    let name_length = units.clone().position(|unit| unit == 0)?;
    let name = Text::from_utf16(units);
    let mut path = rest.get((name_length + 1) * 2..)?.get(..path_length)?;

    // The path is a list of steps, such as a controller, a disk and a file.
    let mut is_installed = false;
    while let [kind, subkind, low, high, ..] = *path {
        let length = usize::from(u16::from_le_bytes([low, high]));
        if length < 4 || kind == 0x7F {
            break;
        }
        is_installed |= (kind, subkind) == (4, 4); // a file
        path = path.get(length..).unwrap_or(&[]);
    }
    Some(Entry { name, is_installed })
}

/// Would this start a program with this name?
pub(super) fn is_program(entry: &[u8], name: &str) -> bool {
    parse_entry(entry).is_some_and(|entry| entry.is_installed && entry.name.as_str() == name)
}

/// Finds the first boot entry that is not this kernel and that fits.
fn find_entry(fits: impl Fn(&Entry) -> bool) -> Option<(u16, Entry)> {
    let current = get_number("BootCurrent");
    let mut order = [0; 256];
    let order = get_variable(&Name::new("BootOrder"), &GLOBAL, &mut order)?;
    order.as_chunks().0.iter().find_map(|&number| {
        let number = u16::from_le_bytes(number);
        if Some(number) == current {
            return None;
        }
        let mut data = [0; 2048];
        let data = get_variable(&Name::of_entry(number), &GLOBAL, &mut data)?;
        let entry = parse_entry(data).filter(&fits)?;
        Some((number, entry))
    })
}

fn boot_next(number: u16) -> Result<(), &'static str> {
    set_variable(&Name::new("BootNext"), &GLOBAL, &number.to_le_bytes())
}

/// Asks the firmware to do something special at the next start, if it can.
fn request(flag: u64) -> Result<bool, &'static str> {
    if get_flags("OsIndicationsSupported") & flag == 0 {
        return Ok(false);
    }
    let flags = get_flags("OsIndications") | flag;
    set_variable(&Name::new("OsIndications"), &GLOBAL, &flags.to_le_bytes())?;
    Ok(true)
}

/// Makes the firmware go somewhere at the next start, and only then. Returns the
/// name of what it will start.
pub fn choose_next(location: Location) -> Result<Text, &'static str> {
    const TO_SETTINGS: u64 = 1 << 0;
    const TO_OS_RECOVERY: u64 = 1 << 5;
    let text = |text: &str| Text::new(text.chars());

    match location {
        Location::Kernel => {
            // Without this the firmware starts whatever is first on its list,
            // which is the best we can do if it does not say what we are.
            if let Some(current) = get_number("BootCurrent") {
                boot_next(current)?;
            }
            Ok(text("unoKernel"))
        }
        Location::Os => {
            let (number, entry) = find_entry(|entry| entry.is_installed && !entry.is_recovery())
                .ok_or("there is no other operating system")?;
            boot_next(number)?;
            Ok(entry.name)
        }
        Location::Recovery => {
            if let Some((number, entry)) = find_entry(Entry::is_recovery) {
                boot_next(number)?;
                Ok(entry.name)
            // The firmware can also have a recovery of its own, but that only
            // looks for something to start, and would find this kernel again.
            } else if request(TO_OS_RECOVERY)? {
                Ok(text("the recovery system"))
            } else {
                Err("there is no recovery system")
            }
        }
        Location::Settings => {
            if request(TO_SETTINGS)? {
                Ok(text("the firmware settings"))
            } else {
                Err("the firmware cannot open its settings by itself")
            }
        }
    }
}

/// Restarts the device. Only returns if that does not work.
pub fn restart() {
    reset(0);
}

/// Turns the device off. Only returns if that does not work.
pub fn power_off() {
    reset(2);
}

fn reset(kind: u32) {
    // SAFETY: there is no data, so the pointer may be null.
    call(|s| unsafe { (s.reset_system)(kind, SUCCESS, 0, ptr::null()) });
}

pub fn self_test() {
    let time = time().expect("the firmware has a clock");
    assert!(
        time.year >= 2026 && (1..=12).contains(&time.month),
        "{time}"
    );

    let seconds = |year, month, day, hour| {
        Time {
            year,
            month,
            day,
            hour,
            ..Time::default()
        }
        .seconds()
    };
    assert_eq!(seconds(1970, 1, 1, 1), Some(3600));
    assert_eq!(seconds(2000, 2, 29, 0), Some(951_782_400));
    assert_eq!(seconds(2000, 3, 1, 0), Some(951_868_800));
    assert_eq!(seconds(2026, 12, 31, 23), Some(1_798_758_000));
    assert_eq!(seconds(1969, 12, 31, 0), None);
    assert_eq!(seconds(2026, 13, 1, 0), None);

    // Variables of our own, so that this cannot disturb anything.
    let vendor = Guid(0x756e_6f4b, 0x6572, 0x6e65, *b"selftest");
    let name = Name::new("Test");
    let mut buffer = [0; 16];
    assert_eq!(set_variable(&name, &vendor, b"stored"), Ok(()));
    assert_eq!(
        get_variable(&name, &vendor, &mut buffer),
        Some(&b"stored"[..])
    );
    assert_eq!(get_variable(&name, &vendor, &mut buffer[..3]), None);
    assert_eq!(set_variable(&name, &vendor, b""), Ok(()));
    assert_eq!(get_variable(&name, &vendor, &mut buffer), None);

    assert_eq!(Name::of_entry(0x1A2F).0[..9], Name::new("Boot1A2F").0[..9]);

    // Attributes, path length, the name "Hi", a disk, a file, and the end.
    let entry = b"\x01\0\0\0\x0E\0H\0i\0\0\0\x04\x01\x04\0\x04\x04\x06\0a\0\x7F\xFF\x04\0";
    let parsed = parse_entry(entry).expect("the entry is good");
    assert_eq!((parsed.name.as_str(), parsed.is_installed), ("Hi", true));
    let mut disk = *entry;
    disk[17] = 6; // not a file any more
    assert!(!parse_entry(&disk).expect("the entry is good").is_installed);
    let mut inactive = *entry;
    inactive[0] = 0;
    assert_eq!(parse_entry(&inactive), None);
    // Cut off anywhere, it must be refused.
    for length in 0..entry.len() {
        assert_eq!(parse_entry(&entry[..length]), None, "length {length}");
    }
}

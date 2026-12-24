//! SMBIOS tables, where the manufacturer describes the device.

use crate::util::text::Text;
use core::{ptr, slice};

/// No real table comes close to this.
const MAX_LENGTH: usize = 1024 * 1024;

const SYSTEM: u8 = 1;
const END: u8 = 127;

pub struct Device {
    pub manufacturer: Text,
    pub product: Text,
}

/// # Safety
/// `entry` must be the SMBIOS entry point from the firmware, and all memory the
/// firmware uses must be mapped.
pub unsafe fn read_device(entry: u64) -> Option<Device> {
    let entry = entry as *const u8;
    // SAFETY: the caller promises that the firmware's tables are here.
    let (address, length) = unsafe {
        if ptr::read(entry.cast::<[u8; 5]>()) == *b"_SM3_" {
            (
                entry.add(0x10).cast::<u64>().read_unaligned(),
                entry.add(0x0C).cast::<u32>().read_unaligned() as usize,
            )
        } else if ptr::read(entry.cast::<[u8; 4]>()) == *b"_SM_" {
            (
                entry.add(0x18).cast::<u32>().read_unaligned().into(),
                entry.add(0x16).cast::<u16>().read_unaligned().into(),
            )
        } else {
            return None;
        }
    };
    if address == 0 || length > MAX_LENGTH {
        return None;
    }
    // SAFETY: as above.
    find_device(unsafe { slice::from_raw_parts(address as *const u8, length) })
}

/// Goes through the table. Every structure is followed by its texts, each of
/// which ends with a zero, and then one more zero.
fn find_device(mut table: &[u8]) -> Option<Device> {
    loop {
        let (kind, length) = (*table.first()?, usize::from(*table.get(1)?));
        if kind == END || length < 4 {
            return None;
        }
        let (fields, texts) = table.split_at_checked(length)?;
        if kind == SYSTEM {
            // Texts are numbered from 1, and 0 means that there is none.
            let text = |field: usize| {
                let number = usize::from(*fields.get(field)?).checked_sub(1)?;
                let text = texts.split(|&byte| byte == 0).nth(number)?;
                Some(Text::new(text.iter().map(|&byte| char::from(byte))))
            };
            return Some(Device {
                manufacturer: text(4).unwrap_or(Text::EMPTY),
                product: text(5).unwrap_or(Text::EMPTY),
            });
        }
        let end = texts.windows(2).position(|pair| pair == [0, 0])?;
        table = &texts[end + 2..];
    }
}

pub fn self_test() {
    let device = find_device(
        b"\x00\x05\0\0\x01Some text\0More\0\0\x02\x04\0\0\0\0\x01\x06\0\0\x02\x01Product \0Maker\0\0",
    );
    let device = device.expect("the device is in the table");
    assert_eq!(device.manufacturer.as_str(), "Maker");
    assert_eq!(device.product.as_str(), "Product");
    // Damaged tables must not cause trouble.
    for table in [
        &b""[..],
        b"\x01",
        b"\0\0\0\0",
        b"\x01\xFF\0",
        b"\0\x04\0\0ab",
    ] {
        assert!(find_device(table).is_none());
    }
    assert!(find_device(b"\x7F\x04\0\0\0\0\x01\x06\0\0\x01\x01A\0\0").is_none());
}

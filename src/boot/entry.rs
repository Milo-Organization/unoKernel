//! Adds the kernel to the list of systems that the firmware can start.

use super::firmware::{GLOBAL, Name, exists, get_variable, set_variable};

/// A partition, the way that boot entries find it.
pub struct Place {
    pub number: u32,
    pub first_sector: u64,
    pub sectors: u64,
    pub id: [u8; 16],
}

const FILE: &str = "\\EFI\\BOOT\\BOOTX64.EFI";
const MOST: usize = 256;

/// Puts an entry together, and returns its length.
fn build(name: &str, place: &Place, entry: &mut [u8; MOST]) -> usize {
    const ACTIVE: u32 = 1;
    /// How long the step is that finds the partition.
    const PARTITION: usize = 42;

    let mut length = 0;
    let mut put = |data: &[u8]| {
        entry[length..length + data.len()].copy_from_slice(data);
        length += data.len();
    };
    let file = 4 + (FILE.len() + 1) * 2;
    put(&ACTIVE.to_le_bytes());
    put(&((PARTITION + file + 4) as u16).to_le_bytes());
    for unit in name.encode_utf16().chain([0]) {
        put(&unit.to_le_bytes());
    }
    put(&[4, 1, PARTITION as u8, 0]);
    put(&place.number.to_le_bytes());
    put(&place.first_sector.to_le_bytes());
    put(&place.sectors.to_le_bytes());
    put(&place.id);
    // The disk has the new kind of table, and the partition a number of its own.
    put(&[2, 2]);
    put(&[4, 4, file as u8, 0]);
    for unit in FILE.encode_utf16().chain([0]) {
        put(&unit.to_le_bytes());
    }
    put(&[0x7F, 0xFF, 4, 0]);
    length
}

/// Adds the kernel at the start or the end of the list. If it is in there
/// already, there is no second one.
pub fn add(name: &str, place: &Place, is_first: bool) -> Result<(), &'static str> {
    let mut entry = [0; MOST];
    let length = build(name, place, &mut entry);
    let entry = &entry[..length];

    let list = Name::new("BootOrder");
    let mut buffer = [0; 512];
    let old = match get_variable(&list, &GLOBAL, &mut buffer) {
        Some(old) => old.as_chunks::<2>().0,
        None if exists(&list, &GLOBAL) => return Err("the list of systems cannot be read"),
        None => &[],
    };
    let has_it = |&number: &u16| {
        let mut buffer = [0; MOST];
        let name = Name::of_entry(number);
        get_variable(&name, &GLOBAL, &mut buffer).is_some_and(|other| other == entry)
    };
    let numbers = old.iter().map(|&number| u16::from_le_bytes(number));
    let known = numbers.clone().find(has_it);
    let number = match known {
        Some(number) => number,
        None => {
            let mut free = 0..0x1000;
            let number = free.find(|&number| !exists(&Name::of_entry(number), &GLOBAL));
            let number = number.ok_or("the firmware's list of systems is full")?;
            set_variable(&Name::of_entry(number), &GLOBAL, entry)?;
            number
        }
    };
    if known.is_some() && !is_first {
        return Ok(());
    }

    let mut new = [0; 514];
    let others = numbers.filter(|&other| other != number);
    let first = is_first.then_some(number);
    let last = (!is_first).then_some(number);
    let mut count = 0;
    for (to, number) in new
        .as_chunks_mut()
        .0
        .iter_mut()
        .zip(first.into_iter().chain(others).chain(last))
    {
        *to = number.to_le_bytes();
        count += 2;
    }
    set_variable(&list, &GLOBAL, &new[..count])
}

pub fn self_test() {
    let place = Place {
        number: 3,
        first_sector: 2048,
        sectors: 4096,
        id: [7; 16],
    };
    let mut entry = [0; MOST];
    let length = build("unoKernel", &place, &mut entry);
    assert!(super::firmware::is_program(&entry[..length], "unoKernel"));
}

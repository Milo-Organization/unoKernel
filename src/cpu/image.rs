//! Where the parts of the running kernel are in memory. The firmware loads the
//! kernel together with the headers of its file, which list the sections.

use super::paging::Access;
use crate::memory::frames::FRAME_SIZE;

const CAN_EXECUTE: u32 = 1 << 29;
const CAN_WRITE: u32 = 1 << 31;

unsafe extern "C" {
    /// The linker puts this at the start of the image.
    #[link_name = "__ImageBase"]
    static IMAGE_BASE: u8;
}

/// Part of the kernel, in whole pages.
pub struct Section {
    pub start: u64,
    pub size: u64,
    pub access: Access,
}

/// Reads a field of the headers, at an offset from the start of the image.
fn read<T: Copy>(offset: u64) -> T {
    // SAFETY: the headers were made by our own linker and stay loaded. This is
    // private, and only called for fields that exist.
    unsafe {
        (&raw const IMAGE_BASE)
            .add(offset as usize)
            .cast::<T>()
            .read_unaligned()
    }
}

/// Everything the kernel is made of, including the headers.
pub fn sections() -> impl Iterator<Item = Section> {
    let base = &raw const IMAGE_BASE as u64;
    let file_header = u64::from(read::<u32>(0x3C)) + 4;
    let count = u64::from(read::<u16>(file_header + 2));
    let optional_header = file_header + 20;
    let table = optional_header + u64::from(read::<u16>(file_header + 16));
    let headers = Section {
        start: base,
        size: u64::from(read::<u32>(optional_header + 60)).next_multiple_of(FRAME_SIZE),
        access: Access::ReadOnly,
    };
    let sections = (0..count).map(move |i| {
        let section = table + i * 40;
        let flags: u32 = read(section + 36);
        Section {
            start: base + u64::from(read::<u32>(section + 12)),
            size: u64::from(read::<u32>(section + 8)).next_multiple_of(FRAME_SIZE),
            access: match (flags & CAN_WRITE != 0, flags & CAN_EXECUTE != 0) {
                (true, true) => panic!("a section is both writable and executable"),
                (true, false) => Access::ReadWrite,
                (false, true) => Access::Execute,
                (false, false) => Access::ReadOnly,
            },
        }
    });
    core::iter::once(headers).chain(sections)
}

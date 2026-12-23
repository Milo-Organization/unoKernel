//! Page tables: which memory the CPU may use, and for what.
//!
//! The kernel sees physical memory at its own address ("identity mapped"). Only
//! memory that exists is mapped, code cannot be changed, and nothing but code
//! can be executed.

use super::registers;
use crate::frames::{FRAME_SIZE, FrameAllocator};
use crate::sync::SpinLock;
use crate::uefi::{BootInfo, MemoryKind};
use core::arch::asm;
use core::ptr;

const LARGE_PAGE: u64 = 2 * 1024 * 1024;

/// The first address after the lower half of the address space. Physical
/// memory has to be below it to be identity mapped.
const HALF: u64 = 1 << 47;

// Bits of a page table entry.
const PRESENT: u64 = 1 << 0;
const WRITABLE: u64 = 1 << 1;
/// Both bits together turn caching off.
const UNCACHED: u64 = 1 << 3 | 1 << 4;
const LARGE: u64 = 1 << 7;
const NO_EXECUTE: u64 = 1 << 63;
const ADDRESS: u64 = 0x000F_FFFF_FFFF_F000;
/// Picks the write-combining memory type that `init` sets up. Which bit does
/// that depends on the size of the page.
const COMBINE_SMALL: u64 = 1 << 7;
const COMBINE_LARGE: u64 = 1 << 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    ReadOnly,
    ReadWrite,
    Execute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caching {
    Normal,
    /// Collects writes and sends them in bursts. Made for screen memory, where
    /// it is many times faster than not caching.
    WriteCombining,
    /// Every access goes straight to the device.
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError {
    /// An address or size is not a multiple of the page size.
    Misaligned,
    /// The CPU cannot address this.
    OutOfRange,
    AlreadyMapped,
    NotMapped,
    OutOfMemory,
}

/// What an address leads to.
#[derive(Debug, PartialEq, Eq)]
pub struct Mapping {
    pub physical: u64,
    pub access: Access,
    pub caching: Caching,
}

/// What to do with pages that are mapped already.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Existing {
    Refuse,
    Keep,
}

pub struct AddressSpace {
    /// Physical address of the top table.
    root: u64,
    /// 4, or 5 if the firmware turned on 57-bit addresses.
    levels: u32,
}

impl AddressSpace {
    /// An address space with nothing in it.
    fn new(levels: u32, frames: &mut FrameAllocator) -> Result<Self, MapError> {
        Ok(Self {
            root: new_table(frames)?,
            levels,
        })
    }

    /// Makes physical memory appear at a virtual address. If this fails, the
    /// pages before the one that failed stay mapped.
    ///
    /// # Safety
    /// If this address space is in use, the new mapping must not give anyone
    /// access that breaks Rust's rules, such as a second way to write to memory
    /// that is borrowed.
    pub unsafe fn map(
        &mut self,
        start: u64,
        physical: u64,
        size: u64,
        access: Access,
        caching: Caching,
        frames: &mut FrameAllocator,
    ) -> Result<(), MapError> {
        self.map_range(
            start,
            physical,
            size,
            access,
            caching,
            Existing::Refuse,
            frames,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "only the two callers above and below"
    )]
    fn map_range(
        &mut self,
        start: u64,
        physical: u64,
        size: u64,
        access: Access,
        caching: Caching,
        existing: Existing,
        frames: &mut FrameAllocator,
    ) -> Result<(), MapError> {
        if !(start | physical | size).is_multiple_of(FRAME_SIZE) {
            return Err(MapError::Misaligned);
        }
        if !is_addressable(start, size) || !physical.checked_add(size).is_some_and(|e| e <= 1 << 52)
        {
            return Err(MapError::OutOfRange);
        }
        let mut done = 0;
        while done < size {
            let (from, to) = (start + done, physical + done);
            // Large pages need fewer tables and are faster to look up.
            if (from | to).is_multiple_of(LARGE_PAGE) && size - done >= LARGE_PAGE {
                let entry = to | LARGE | flags(access, caching, COMBINE_LARGE);
                match self.set(from, 2, entry, frames) {
                    Ok(()) => {
                        done += LARGE_PAGE;
                        continue;
                    }
                    // Part of it is mapped, so fill in the rest in small pages.
                    Err(MapError::AlreadyMapped) if existing == Existing::Keep => {}
                    Err(error) => return Err(error),
                }
            }
            let entry = to | flags(access, caching, COMBINE_SMALL);
            match self.set(from, 1, entry, frames) {
                Err(MapError::AlreadyMapped) if existing == Existing::Keep => {}
                result => result?,
            }
            done += FRAME_SIZE;
        }
        Ok(())
    }

    /// Writes one entry, adding the tables that lead to it. Level 1 entries
    /// cover 4 KiB, level 2 entries 2 MiB.
    fn set(
        &mut self,
        address: u64,
        level: u32,
        new: u64,
        frames: &mut FrameAllocator,
    ) -> Result<(), MapError> {
        let mut table = self.root;
        for level in (level + 1..=self.levels).rev() {
            let entry = entry_of(table, address, level);
            // SAFETY: `table` is one of our tables, which are identity mapped.
            let value = unsafe { entry.read_volatile() };
            if value & PRESENT == 0 {
                table = new_table(frames)?;
                // The pages themselves decide what is allowed.
                // SAFETY: as above.
                unsafe { entry.write_volatile(table | PRESENT | WRITABLE) };
            } else if value & LARGE != 0 {
                return Err(MapError::AlreadyMapped);
            } else {
                table = value & ADDRESS;
            }
        }
        let entry = entry_of(table, address, level);
        // SAFETY: as above. The CPU never remembers that an address was not
        // mapped, so there is nothing to make it forget.
        unsafe {
            if entry.read_volatile() & PRESENT != 0 {
                return Err(MapError::AlreadyMapped);
            }
            entry.write_volatile(new);
        }
        Ok(())
    }

    /// Finds the entry that maps an address, and the size of its page.
    fn find(&self, address: u64) -> Option<(*mut u64, u64)> {
        if !is_addressable(address, 1) {
            return None;
        }
        let mut table = self.root;
        for level in (1..=self.levels).rev() {
            let entry = entry_of(table, address, level);
            // SAFETY: `table` is one of our tables, which are identity mapped.
            let value = unsafe { entry.read_volatile() };
            if value & PRESENT == 0 {
                return None;
            }
            if level == 1 || value & LARGE != 0 {
                return Some((entry, FRAME_SIZE << (9 * (level - 1))));
            }
            table = value & ADDRESS;
        }
        None
    }

    /// Removes one 4 KiB page and returns the physical address it led to.
    ///
    /// # Safety
    /// Nothing may use the page any more.
    pub unsafe fn unmap(&mut self, address: u64) -> Result<u64, MapError> {
        if !address.is_multiple_of(FRAME_SIZE) {
            return Err(MapError::Misaligned);
        }
        let (entry, size) = self.find(address).ok_or(MapError::NotMapped)?;
        if size != FRAME_SIZE {
            // Splitting large pages can wait until something needs it.
            return Err(MapError::Misaligned);
        }
        // SAFETY: the entry is ours, and the caller is done with the page. The
        // CPU may remember the old entry, so make it forget.
        unsafe {
            let physical = entry.read_volatile() & ADDRESS;
            entry.write_volatile(0);
            asm!("invlpg [{}]", in(reg) address, options(nostack, preserves_flags));
            Ok(physical)
        }
    }

    pub fn look_up(&self, address: u64) -> Option<Mapping> {
        let (entry, size) = self.find(address)?;
        // SAFETY: the entry is in one of our tables.
        let value = unsafe { entry.read_volatile() };
        let combine = if size == FRAME_SIZE {
            COMBINE_SMALL
        } else {
            COMBINE_LARGE
        };
        Some(Mapping {
            physical: (value & ADDRESS & !(size - 1)) + address % size,
            access: match (value & WRITABLE != 0, value & NO_EXECUTE == 0) {
                (true, _) => Access::ReadWrite,
                (false, true) => Access::Execute,
                (false, false) => Access::ReadOnly,
            },
            caching: if value & UNCACHED == UNCACHED {
                Caching::Off
            } else if value & combine != 0 {
                Caching::WriteCombining
            } else {
                Caching::Normal
            },
        })
    }
}

fn flags(access: Access, caching: Caching, combine: u64) -> u64 {
    let access = match access {
        Access::ReadOnly => NO_EXECUTE,
        Access::ReadWrite => WRITABLE | NO_EXECUTE,
        Access::Execute => 0,
    };
    let caching = match caching {
        Caching::Normal => 0,
        Caching::WriteCombining => combine,
        Caching::Off => UNCACHED,
    };
    PRESENT | access | caching
}

/// Is the whole range inside one half of the address space? The addresses
/// between the halves do not exist.
fn is_addressable(start: u64, size: u64) -> bool {
    let Some(last) = start.checked_add(size.saturating_sub(1)) else {
        return false;
    };
    last < HALF || start >= HALF.wrapping_neg()
}

fn entry_of(table: u64, address: u64, level: u32) -> *mut u64 {
    let index = address >> (12 + 9 * (level - 1)) & 511;
    (table + index * 8) as *mut u64
}

fn new_table(frames: &mut FrameAllocator) -> Result<u64, MapError> {
    // The frame now belongs to the page tables, which are never freed.
    let address = frames.allocate().ok_or(MapError::OutOfMemory)?.address();
    // SAFETY: the frame is ours, and identity mapped.
    unsafe { ptr::write_bytes(address as *mut u8, 0, FRAME_SIZE as usize) };
    Ok(address)
}

static KERNEL_SPACE: SpinLock<Option<AddressSpace>> = SpinLock::new(None);

/// Builds the kernel's address space and switches to it. The firmware's page
/// tables are out of use afterwards.
///
/// # Safety
/// Must be called once, on the only running CPU, after `cpu::init`. `info` must
/// describe this machine.
pub unsafe fn init(info: &BootInfo, frames: &mut FrameAllocator) -> Result<(), MapError> {
    assert!(supports_no_execute(), "this CPU cannot protect data pages");
    let mut space = AddressSpace::new(paging_levels(), frames)?;

    // The kernel's own sections go first, because the first mapping wins.
    for section in super::image::sections() {
        // SAFETY: nobody uses this address space yet.
        unsafe {
            space.map(
                section.start,
                section.start,
                section.size,
                section.access,
                Caching::Normal,
                frames,
            )?;
        }
    }
    if let Some(screen) = info.framebuffer {
        let start = screen.base as u64;
        let first = start / FRAME_SIZE * FRAME_SIZE;
        let end = (start + screen.bytes() as u64).next_multiple_of(FRAME_SIZE);
        // SAFETY: as above.
        unsafe {
            space.map(
                first,
                first,
                end - first,
                Access::ReadWrite,
                Caching::WriteCombining,
                frames,
            )?;
        }
    }
    // Then everything else that is real memory. Page 0 stays out, so that using
    // a null pointer is always caught.
    for region in info.memory_map.regions() {
        if region.kind == MemoryKind::Unavailable || region.pages == 0 {
            continue;
        }
        let size = region.pages.checked_mul(FRAME_SIZE);
        let end = size.and_then(|size| region.start.checked_add(size));
        let end = end.ok_or(MapError::OutOfRange)?;
        let start = region.start.max(FRAME_SIZE);
        if start < end {
            space.map_range(
                start,
                start,
                end - start,
                Access::ReadWrite,
                Caching::Normal,
                Existing::Keep,
                frames,
            )?;
        }
    }
    for (_, guard) in super::guard_pages() {
        // SAFETY: guard pages exist to never be used.
        unsafe { space.unmap(guard)? };
    }

    // SAFETY: everything the kernel uses is mapped where it was before.
    unsafe { activate(&space) };
    *KERNEL_SPACE.lock() = Some(space);
    Ok(())
}

const EXTENDED_FEATURES: u32 = 0xC000_0080;
const ENABLE_NO_EXECUTE: u64 = 1 << 11;
const PAGE_ATTRIBUTES: u32 = 0x277;
/// The memory types that page table entries can choose from, one byte each. This
/// is the standard list, except that entry 4 is write combining.
const MEMORY_TYPES: u64 = 0x0007_0401_0007_0406;
const CR0_WRITE_PROTECT: u64 = 1 << 16;
const CR4_GLOBAL_PAGES: u64 = 1 << 7;
const CR4_FIVE_LEVELS: u64 = 1 << 12;

/// # Safety
/// `space` must map everything in use at its current address.
unsafe fn activate(space: &AddressSpace) {
    // SAFETY: these settings only affect paging, and the caller promises that
    // `space` is complete.
    unsafe {
        registers::write(
            EXTENDED_FEATURES,
            registers::read(EXTENDED_FEATURES) | ENABLE_NO_EXECUTE,
        );
        registers::write(PAGE_ATTRIBUTES, MEMORY_TYPES);

        let cr4: u64;
        asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags));
        let cr0: u64;
        asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags));
        asm!(
            "mov cr3, {root}",
            // The CPU keeps pages marked global across that. Turning the
            // feature off makes it forget them too.
            "mov cr4, {cr4}",
            // Read-only pages do not bind the kernel without this.
            "mov cr0, {cr0}",
            // The screen changed its memory type, so empty the caches.
            "wbinvd",
            root = in(reg) space.root,
            cr4 = in(reg) cr4 & !CR4_GLOBAL_PAGES,
            cr0 = in(reg) cr0 | CR0_WRITE_PROTECT,
            options(nostack, preserves_flags)
        );
    }
}

fn paging_levels() -> u32 {
    let cr4: u64;
    // SAFETY: reading CR4 has no side effects.
    unsafe { asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags)) };
    if cr4 & CR4_FIVE_LEVELS != 0 { 5 } else { 4 }
}

fn supports_no_execute() -> bool {
    use core::arch::x86_64::__cpuid;
    __cpuid(0x8000_0000).eax >= 0x8000_0001 && __cpuid(0x8000_0001).edx & 1 << 20 != 0
}

/// Maps the registers of a device, at their own address.
///
/// # Safety
/// There must be a device at the address, and `init` must have run.
pub unsafe fn map_device(
    address: u64,
    size: u64,
    frames: &mut FrameAllocator,
) -> Result<(), MapError> {
    let mut space = KERNEL_SPACE.lock();
    let space = space.as_mut().ok_or(MapError::NotMapped)?;
    let end = address.checked_add(size).ok_or(MapError::OutOfRange)?;
    let mut page = address / FRAME_SIZE * FRAME_SIZE;
    while page < end {
        // Small devices can share a page.
        let wanted = Mapping {
            physical: page,
            access: Access::ReadWrite,
            caching: Caching::Off,
        };
        if space.look_up(page) != Some(wanted) {
            // SAFETY: the caller promises that this is a device, not memory.
            unsafe {
                space.map(
                    page,
                    page,
                    FRAME_SIZE,
                    Access::ReadWrite,
                    Caching::Off,
                    frames,
                )?;
            }
        }
        page += FRAME_SIZE;
    }
    Ok(())
}

/// Checks the tables, and that the CPU enforces them.
pub fn self_test(info: &BootInfo, frames: &mut FrameAllocator) {
    use super::exceptions::{can_execute, can_read, can_write};
    use crate::sync::BootCell;

    static CONSTANT: u64 = 5;
    /// The machine code for "return", in memory that is not for code.
    static DATA: BootCell<[u8; 16]> = BootCell::new([0xC3; 16]);

    let code = self_test as *const () as u64;
    let constant = &raw const CONSTANT as u64;
    let data = DATA.as_ptr() as u64;
    assert_eq!(
        (
            can_read(code),
            can_write(code),
            can_execute(code_that_returns())
        ),
        (true, false, true),
        "code"
    );
    assert_eq!(
        (can_read(constant), can_write(constant)),
        (true, false),
        "constants"
    );
    assert_eq!(
        (can_read(data), can_write(data), can_execute(data)),
        (true, true, false),
        "data"
    );
    assert!(!can_read(0), "null must not be readable");
    for (name, guard) in super::guard_pages() {
        assert!(!can_read(guard + FRAME_SIZE - 1), "{name} guard page");
        assert!(can_read(guard + FRAME_SIZE), "{name}");
    }

    let mut space = KERNEL_SPACE.lock();
    let space = space.as_mut().expect("paging is set up");
    for region in info.memory_map.regions().filter(|r| r.pages > 0) {
        let last = region.start + (region.pages - 1) * FRAME_SIZE;
        for address in [region.start.max(FRAME_SIZE), last] {
            if matches!(region.kind, MemoryKind::Free | MemoryKind::Reclaimable) && address != 0 {
                let expected = Mapping {
                    physical: address,
                    access: Access::ReadWrite,
                    caching: Caching::Normal,
                };
                assert_eq!(space.look_up(address), Some(expected));
            }
        }
    }
    if let Some(screen) = info.framebuffer {
        let last = screen.base as u64 + screen.bytes() as u64 - 1;
        for address in [screen.base as u64, last] {
            let mapping = space.look_up(address).expect("the screen is mapped");
            assert_eq!(mapping.physical, address);
            assert_eq!(mapping.caching, Caching::WriteCombining);
        }
    }
    test_mapping(space, frames);
}

/// The address of a lone return instruction.
fn code_that_returns() -> u64 {
    #[unsafe(naked)]
    extern "sysv64" fn nothing() {
        core::arch::naked_asm!("ret")
    }
    nothing as *const () as u64
}

fn test_mapping(space: &mut AddressSpace, frames: &mut FrameAllocator) {
    use super::exceptions::{can_execute, can_read, can_write};
    // The start of the upper half, which the kernel does not use yet.
    const START: u64 = HALF.wrapping_neg();

    let first = frames.allocate().expect("a frame is free");
    let second = frames.allocate().expect("a frame is free");
    let mut map = |space: &mut AddressSpace, start, physical, size, access| {
        // SAFETY: the test owns these frames, and only uses raw pointers.
        unsafe { space.map(start, physical, size, access, Caching::Normal, frames) }
    };
    let page = FRAME_SIZE;

    assert!(!can_read(START));
    assert_eq!(
        map(space, START, first.address(), page, Access::ReadWrite),
        Ok(())
    );
    // Both addresses have to lead to the same memory.
    // SAFETY: the frame is ours and mapped twice.
    unsafe {
        (first.address() as *mut u64).write_volatile(0x1234);
        assert_eq!((START as *const u64).read_volatile(), 0x1234);
        (START as *mut u64).write_volatile(0x5678);
        assert_eq!((first.address() as *const u64).read_volatile(), 0x5678);
    }
    assert!(!can_execute(START));
    assert_eq!(
        map(space, START, second.address(), page, Access::ReadWrite),
        Err(MapError::AlreadyMapped)
    );
    assert_eq!(
        map(
            space,
            START + page,
            second.address(),
            page,
            Access::ReadOnly
        ),
        Ok(())
    );
    assert!(can_read(START + page) && !can_write(START + page));

    for (start, physical, size, error) in [
        (START + 1, 0, page, MapError::Misaligned),
        (START, 0, page + 8, MapError::Misaligned),
        (HALF, 0, page, MapError::OutOfRange),
        (HALF - page, 0, 2 * page, MapError::OutOfRange),
        (START - page, 0, 2 * page, MapError::OutOfRange),
        (0u64.wrapping_sub(page), 0, 2 * page, MapError::OutOfRange),
        (START, 1 << 52, page, MapError::OutOfRange),
    ] {
        let result = map(space, start, physical, size, Access::ReadOnly);
        assert_eq!(result, Err(error), "mapping {start:#x}");
    }

    // The CPU has used these pages, so this also checks that it forgets them.
    // SAFETY: the test is done with them.
    unsafe {
        assert_eq!(space.unmap(START), Ok(first.address()));
        assert_eq!(space.unmap(START + page), Ok(second.address()));
        assert_eq!(space.unmap(START), Err(MapError::NotMapped));
    }
    assert!(!can_read(START) && !can_read(START + page));
    frames.free(first);
    frames.free(second);
}

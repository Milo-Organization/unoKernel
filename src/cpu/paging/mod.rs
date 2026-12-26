//! Page tables: which memory the CPU may use, and for what.
//!
//! The kernel sees physical memory at its own address ("identity mapped"). Only
//! memory that exists is mapped, code cannot be changed, and nothing but code
//! can be executed.

mod programs;
mod start;
mod test;
pub use start::{first_cr4, init, prepare_start, use_here};
pub use test::self_test;

use super::context::VectorRegisters;
use crate::memory::frames::{FRAME_SIZE, FrameAllocator};
use crate::util::sync::SpinLock;
use core::arch::asm;
use core::ops::Range;
use core::ptr;
use core::sync::atomic::{AtomicU64, Ordering};

const LARGE_PAGE: u64 = 2 * 1024 * 1024;

/// The first address after the lower half of the address space. Physical
/// memory has to be below it to be identity mapped.
const HALF: u64 = 1 << 47;

/// The addresses that belong to programs, and lead somewhere else in each of
/// them. No PC has physical memory or devices this far up. The range is what a
/// single entry of the fourth level covers.
pub const PROGRAMS: Range<u64> = 1 << 46..(1 << 46) + (1 << 39);

// Bits of a page table entry.
const PRESENT: u64 = 1 << 0;
const WRITABLE: u64 = 1 << 1;
/// Programs may use it, and not only the kernel.
const FOR_PROGRAMS: u64 = 1 << 2;
/// Both bits together turn caching off.
const UNCACHED: u64 = 1 << 3 | 1 << 4;
const LARGE: u64 = 1 << 7;
/// The CPU ignores this bit. The page does not belong to the program that it is
/// in, so it stays when that ends.
const BORROWED: u64 = 1 << 9;
const NO_EXECUTE: u64 = 1 << 63;
const ADDRESS: u64 = 0x000F_FFFF_FFFF_F000;
/// Picks the write-combining memory type that `init` sets up. Which bit does
/// that depends on the size of the page.
const COMBINE_SMALL: u64 = 1 << 7;
const COMBINE_LARGE: u64 = 1 << 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Programs cannot use the page at all, but nothing else goes there either.
    Nothing,
    ReadOnly,
    ReadWrite,
    Execute,
    /// The firmware mixes code and data. Never used for the kernel itself.
    Everything,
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
    /// How many pages belong to the program in it.
    own_pages: u64,
}

impl AddressSpace {
    /// An address space with nothing in it.
    fn new(levels: u32, frames: &mut FrameAllocator) -> Result<Self, MapError> {
        Ok(Self {
            root: new_table(frames)?,
            levels,
            own_pages: 0,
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
        if start < PROGRAMS.end && start + size > PROGRAMS.start {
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
        let shared = if PROGRAMS.contains(&address) {
            FOR_PROGRAMS
        } else {
            0
        };
        let mut table = self.root;
        for level in (level + 1..=self.levels).rev() {
            let entry = entry_of(table, address, level);
            // SAFETY: `table` is one of our tables, which are identity mapped.
            let value = unsafe { entry.read_volatile() };
            if value & PRESENT == 0 {
                table = new_table(frames)?;
                // The pages themselves decide what is allowed.
                // SAFETY: as above.
                unsafe { entry.write_volatile(table | PRESENT | WRITABLE | shared) };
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
            entry.write_volatile(new | shared);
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

    pub fn root(&self) -> u64 {
        self.root
    }
}

fn flags(access: Access, caching: Caching, combine: u64) -> u64 {
    let access = match access {
        Access::Nothing | Access::ReadOnly => NO_EXECUTE,
        Access::ReadWrite => WRITABLE | NO_EXECUTE,
        Access::Execute => 0,
        Access::Everything => WRITABLE,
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
    // The frame now belongs to the page tables. Only `free` gives any back.
    let address = frames.allocate().ok_or(MapError::OutOfMemory)?.address();
    // SAFETY: the frame is ours, and identity mapped.
    unsafe { ptr::write_bytes(address as *mut u8, 0, FRAME_SIZE as usize) };
    Ok(address)
}

static KERNEL_SPACE: SpinLock<Option<AddressSpace>> = SpinLock::new(None);

/// Physical address of the top table of an address space that is only in use
/// while the firmware runs. Its code needs access that the kernel never gets.
static FIRMWARE_ROOT: AtomicU64 = AtomicU64::new(0);

/// Physical address of the kernel's top table.
pub fn kernel_root() -> u64 {
    KERNEL_SPACE.lock().as_ref().map_or(0, |space| space.root)
}

/// Makes this processor forget which pages it has used.
pub fn forget_pages() {
    // SAFETY: loading the same address space again has no other effect. The
    // kernel does not mark pages as global.
    unsafe {
        asm!("mov {root}, cr3", "mov cr3, {root}", root = out(reg) _,
            options(nostack, preserves_flags));
    }
}

/// Leaves the address space of a program.
pub fn use_kernel_space() {
    let root = kernel_root();
    assert_ne!(root, 0, "paging is set up");
    // SAFETY: it has everything that the kernel uses.
    unsafe { asm!("mov cr3, {}", in(reg) root, options(nostack, preserves_flags)) };
}

/// Runs something that calls the firmware. It must not use devices.
pub fn in_firmware_space<R>(action: impl FnOnce() -> R) -> R {
    let root = FIRMWARE_ROOT.load(Ordering::Relaxed);
    assert_ne!(root, 0, "paging is set up");
    // The firmware may change these, and they can belong to a program.
    let mut vectors = VectorRegisters::new();
    vectors.save();
    let (flags, kernel_root): (u64, u64);
    // SAFETY: both address spaces have the kernel and its memory in the same
    // place. Interrupts stay off, because their handlers use devices, which are
    // only mapped in the kernel's.
    unsafe {
        asm!(
            "pushfq", "pop {flags}", "cli",
            "mov {kernel}, cr3", "mov cr3, {root}",
            flags = out(reg) flags,
            kernel = out(reg) kernel_root,
            root = in(reg) root,
        );
        let result = action();
        asm!(
            "mov cr3, {kernel}", "push {flags}", "popfq",
            kernel = in(reg) kernel_root,
            flags = in(reg) flags,
        );
        vectors.load();
        result
    }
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
/// Makes memory that the firmware uses available, whether that is real memory or
/// a device. Refuses memory that belongs to the kernel or to programs.
///
/// # Safety
/// The caller has to know what is there. `init` must have run.
pub unsafe fn map_for_firmware(
    address: u64,
    size: u64,
    frames: &mut FrameAllocator,
) -> Result<(), MapError> {
    let last = address.checked_add(size - 1).ok_or(MapError::OutOfRange)?;
    for address in [address, last] {
        let page = address / FRAME_SIZE * FRAME_SIZE;
        let is_ours = frames.owns(page)
            || super::image::sections()
                .any(|section| (section.start..section.start + section.size).contains(&page));
        if is_ours || page == 0 {
            return Err(MapError::OutOfRange);
        }
        let mapping = KERNEL_SPACE
            .lock()
            .as_ref()
            .and_then(|space| space.look_up(page));
        // Tables and other data of the firmware are there from the start.
        if mapping.is_none_or(|mapping| mapping.access != Access::ReadWrite) {
            // SAFETY: the caller's promise covers this.
            unsafe { map_device(page, FRAME_SIZE, frames)? };
        }
    }
    Ok(())
}

//! Page tables: which memory the CPU may use, and for what.
//!
//! The kernel sees physical memory at its own address ("identity mapped"). Only
//! memory that exists is mapped, code cannot be changed, and nothing but code
//! can be executed.

use super::context::VectorRegisters;
use super::registers;
use crate::abi::Error;
use crate::boot::uefi::{BootInfo, Firmware, MemoryKind};
use crate::memory::frames::{FRAME_SIZE, Frame, FrameAllocator};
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

    /// The entry that leads to everything in `PROGRAMS`.
    fn programs_entry(&self) -> *mut u64 {
        let mut table = self.root;
        if self.levels == 5 {
            // SAFETY: this is one of our tables, and this entry always leads to
            // the next one, because the kernel is there too.
            table = unsafe { entry_of(table, PROGRAMS.start, 5).read_volatile() } & ADDRESS;
        }
        entry_of(table, PROGRAMS.start, 4)
    }

    /// Makes an address space for a program. It has the kernel in it, but only
    /// the kernel can use that part.
    pub fn for_program(frames: &mut FrameAllocator) -> Result<Self, MapError> {
        let kernel = KERNEL_SPACE.lock();
        let kernel = kernel.as_ref().ok_or(MapError::NotMapped)?;
        // Copies only the top, so changes further down show up in all of them.
        let mut copy = |table: u64| {
            let new = new_table(frames)?;
            // SAFETY: one is a table of the kernel, and the other one is ours.
            unsafe { ptr::copy_nonoverlapping(table as *const u64, new as *mut u64, 512) };
            Ok(new)
        };
        let space = Self {
            root: copy(kernel.root)?,
            levels: kernel.levels,
            own_pages: 0,
        };
        if space.levels == 5 {
            // Everything we use is behind one entry, so it needs its own copy.
            let entry = entry_of(space.root, PROGRAMS.start, 5);
            // SAFETY: the table is ours, and nothing uses it yet.
            unsafe {
                match copy(entry.read_volatile() & ADDRESS) {
                    Ok(lower) => entry.write_volatile(lower | PRESENT | WRITABLE | FOR_PROGRAMS),
                    Err(error) => {
                        frames.free(Frame::from_address(space.root));
                        return Err(error);
                    }
                }
            }
        }
        // SAFETY: as above.
        let entry = unsafe { space.programs_entry().read_volatile() };
        assert_eq!(entry & PRESENT, 0, "the kernel is where programs go");
        Ok(space)
    }

    /// Gives a new page of zeros to a program.
    pub fn add_program_page(
        &mut self,
        address: u64,
        access: Access,
        frames: &mut FrameAllocator,
    ) -> Result<(), MapError> {
        if !address.is_multiple_of(FRAME_SIZE) {
            return Err(MapError::Misaligned);
        }
        if !PROGRAMS.contains(&address) {
            return Err(MapError::OutOfRange);
        }
        let page = new_table(frames)?;
        let entry = page | flags(access, Caching::Normal, 0);
        self.set(address, 1, entry, frames).inspect_err(|_| {
            // SAFETY: the page is ours, and did not end up anywhere.
            frames.free(unsafe { Frame::from_address(page) });
        })?;
        self.own_pages += 1;
        Ok(())
    }

    /// The memory that belongs to the program, in bytes. What others lend it does not
    /// count.
    pub fn own_memory(&self) -> u64 {
        self.own_pages * FRAME_SIZE
    }

    /// Lets a program use a page that belongs to something else.
    pub fn lend_page(
        &mut self,
        address: u64,
        physical: u64,
        frames: &mut FrameAllocator,
    ) -> Result<(), MapError> {
        if !(address | physical).is_multiple_of(FRAME_SIZE) {
            return Err(MapError::Misaligned);
        }
        if !PROGRAMS.contains(&address) {
            return Err(MapError::OutOfRange);
        }
        let entry = physical | BORROWED | flags(Access::ReadWrite, Caching::Normal, 0);
        self.set(address, 1, entry, frames)
    }

    /// Does this page belong to the program that it is in?
    pub fn owns_page(&self, address: u64) -> bool {
        self.program_entry(address)
            // SAFETY: the entry is in one of our tables.
            .is_some_and(|entry| unsafe { entry.read_volatile() } & BORROWED == 0)
    }

    /// The entry for a page of a program, if there is one.
    fn program_entry(&self, address: u64) -> Option<*mut u64> {
        let page = Some(address).filter(|address| PROGRAMS.contains(address));
        self.find(page?).map(|(entry, _)| entry)
    }

    /// Changes what a program can do with one of its pages. Processors can still
    /// know the page as it was, see `task::forget_pages`.
    pub fn protect_page(&mut self, address: u64, access: Access) -> Result<(), MapError> {
        let entry = self.program_entry(address).ok_or(MapError::NotMapped)?;
        // SAFETY: the page belongs to the program, and the kernel never depends
        // on what is in it.
        unsafe {
            let page = entry.read_volatile() & (ADDRESS | BORROWED);
            let shared = match access {
                Access::Nothing => 0,
                _ => FOR_PROGRAMS,
            };
            entry.write_volatile(page | shared | flags(access, Caching::Normal, 0));
            asm!("invlpg [{}]", in(reg) address, options(nostack, preserves_flags));
        }
        Ok(())
    }

    /// Takes a page away from the program, and returns its memory.
    /// Other processors can still know the page, see `task::forget_pages`. Until
    /// then, nothing else may use the memory.
    pub fn remove_program_page(&mut self, address: u64) -> Result<u64, MapError> {
        self.program_entry(address).ok_or(MapError::NotMapped)?;
        let is_own = self.owns_page(address);
        // SAFETY: the memory belongs to the program, which does not want it any
        // more, or to something that knows about this.
        let page = unsafe { self.unmap(address) }?;
        self.own_pages -= u64::from(is_own);
        Ok(page)
    }

    /// Finds addresses in a range that nothing is mapped at.
    pub fn find_free(&self, range: Range<u64>, size: u64) -> Option<u64> {
        let mut start = range.start;
        let mut end = start;
        while end - start < size {
            if size > range.end.checked_sub(start)? {
                return None;
            }
            match self.free_until(end) {
                Some(next) => end = next,
                None => {
                    end += FRAME_SIZE;
                    start = end;
                }
            }
        }
        Some(start)
    }

    /// Where the tables have the next entry, if nothing is mapped at an address.
    fn free_until(&self, address: u64) -> Option<u64> {
        let mut table = self.root;
        for level in (1..=self.levels).rev() {
            // SAFETY: `table` is one of our tables, which are identity mapped.
            let value = unsafe { entry_of(table, address, level).read_volatile() };
            if value & PRESENT == 0 {
                let size = FRAME_SIZE << (9 * (level - 1));
                return Some((address / size + 1) * size);
            }
            table = value & ADDRESS;
        }
        None
    }

    /// Frees everything that belongs to the program, and the tables themselves.
    ///
    /// # Safety
    /// This must come from `for_program`, and must not be in use.
    pub unsafe fn free(self, frames: &mut FrameAllocator) {
        /// # Safety
        /// The entry must lead to pages and tables that nothing uses.
        unsafe fn free_below(entry: u64, level: u32, frames: &mut FrameAllocator) {
            if entry & PRESENT == 0 {
                return;
            }
            let address = entry & ADDRESS;
            if level == 0 && entry & BORROWED != 0 {
                return;
            }
            // SAFETY: the caller promises that these are ours. Programs never
            // have large pages, so level 1 is always the end.
            unsafe {
                if level > 0 {
                    for i in 0..512 {
                        let below = (address as *const u64).add(i).read_volatile();
                        free_below(below, level - 1, frames);
                    }
                }
                frames.free(Frame::from_address(address));
            }
        }
        // SAFETY: the caller promises that nothing uses this.
        unsafe {
            free_below(self.programs_entry().read_volatile(), 3, frames);
            if self.levels == 5 {
                let lower = entry_of(self.root, PROGRAMS.start, 5).read_volatile() & ADDRESS;
                frames.free(Frame::from_address(lower));
            }
            frames.free(Frame::from_address(self.root));
        }
    }

    /// Goes through a range of a program's memory, and calls `action` with where
    /// each part really is, how far into the range that is, and how long.
    fn visit_program(
        &self,
        address: u64,
        length: usize,
        is_allowed: impl Fn(Access) -> bool,
        mut action: impl FnMut(*mut u8, usize, usize),
    ) -> Result<(), Error> {
        let mut done = 0;
        while done < length {
            let at = address.checked_add(done as u64).ok_or(Error::BadAddress)?;
            let page = Some(at)
                .filter(|at| PROGRAMS.contains(at))
                .and_then(|at| self.look_up(at))
                .filter(|page| is_allowed(page.access))
                .ok_or(Error::BadAddress)?;
            let left_in_page = (FRAME_SIZE - at % FRAME_SIZE) as usize;
            let part = left_in_page.min(length - done);
            action(page.physical as *mut u8, done, part);
            done += part;
        }
        Ok(())
    }

    /// Copies from the memory of a program.
    pub fn read_program(&self, address: u64, buffer: &mut [u8]) -> Result<(), Error> {
        let to = buffer.as_mut_ptr();
        self.visit_program(
            address,
            buffer.len(),
            |access| access != Access::Nothing,
            |from, done, length| {
                // SAFETY: the page belongs to the program, which is not running, and
                // `done + length` never goes past the end of the buffer.
                unsafe { ptr::copy_nonoverlapping(from, to.add(done), length) };
            },
        )
    }

    /// Copies to the memory of a program, if the program itself could do that.
    pub fn write_program(&mut self, address: u64, data: &[u8]) -> Result<(), Error> {
        self.copy_to_program(address, data, |access| access == Access::ReadWrite)
    }

    /// The same, but also for memory that the program itself may not change.
    pub fn fill_program(&mut self, address: u64, data: &[u8]) -> Result<(), Error> {
        self.copy_to_program(address, data, |_| true)
    }

    fn copy_to_program(
        &mut self,
        address: u64,
        data: &[u8],
        is_allowed: impl Fn(Access) -> bool,
    ) -> Result<(), Error> {
        // Check all of it first, so that nothing changes if part of it is wrong.
        self.visit_program(address, data.len(), &is_allowed, |_, _, _| {})?;
        self.visit_program(address, data.len(), is_allowed, |to, done, length| {
            // SAFETY: as in `read_program`.
            unsafe { ptr::copy_nonoverlapping(data.as_ptr().add(done), to, length) };
        })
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
                _ if PROGRAMS.contains(&address) && value & FOR_PROGRAMS == 0 => Access::Nothing,
                (true, true) => Access::Everything,
                (true, false) => Access::ReadWrite,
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

/// Builds the kernel's address space and switches to it. The firmware's page
/// tables are out of use afterwards.
///
/// # Safety
/// Must be called once, on the only running CPU, after `cpu::init`. `info` must
/// describe this machine.
pub unsafe fn init(info: &BootInfo, frames: &mut FrameAllocator) -> Result<(), MapError> {
    assert!(supports_no_execute(), "this CPU cannot protect data pages");
    let space = build(info, false, frames)?;
    let firmware_space = build(info, true, frames)?;

    *KERNEL_SPACE.lock() = Some(space);
    // SAFETY: everything the kernel uses is mapped where it was before.
    unsafe { use_here() };
    FIRMWARE_ROOT.store(firmware_space.root, Ordering::Relaxed);
    Ok(())
}

/// Maps the kernel, the screen and all memory. For the firmware, it adds what
/// that needs.
fn build(
    info: &BootInfo,
    for_firmware: bool,
    frames: &mut FrameAllocator,
) -> Result<AddressSpace, MapError> {
    let mut space = AddressSpace::new(paging_levels(), frames)?;

    // The kernel's own sections go first, because the first mapping wins.
    for section in super::image::sections() {
        // One page at a time, because a large page could not lose the part that
        // is the guard page of a stack.
        for page in (section.start..section.start + section.size).step_by(FRAME_SIZE as usize) {
            // SAFETY: nobody uses this address space yet.
            unsafe {
                space.map(
                    page,
                    page,
                    FRAME_SIZE,
                    section.access,
                    Caching::Normal,
                    frames,
                )?;
            }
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
        let (access, caching) = match (region.kind, region.used_by) {
            _ if region.pages == 0 => continue,
            (MemoryKind::Unavailable, Firmware::Data) if for_firmware => {
                (Access::ReadWrite, Caching::Off)
            }
            (MemoryKind::Unavailable, _) => continue,
            (_, Firmware::Code) if for_firmware => (Access::Everything, Caching::Normal),
            _ => (Access::ReadWrite, Caching::Normal),
        };
        let size = region.pages.checked_mul(FRAME_SIZE);
        let end = size.and_then(|size| region.start.checked_add(size));
        let end = end.ok_or(MapError::OutOfRange)?;
        let start = region.start.max(FRAME_SIZE);
        if start < end {
            space.map_range(
                start,
                start,
                end - start,
                access,
                caching,
                Existing::Keep,
                frames,
            )?;
        }
    }
    for (_, guard) in super::guard_pages() {
        // SAFETY: guard pages exist to never be used.
        unsafe { space.unmap(guard)? };
    }
    Ok(space)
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

/// The settings that all processors get. The firmware of the first one picked
/// some of them, such as the number of levels.
static CR0: AtomicU64 = AtomicU64::new(0);
static CR4: AtomicU64 = AtomicU64::new(0);

fn read_cr4() -> u64 {
    let cr4: u64;
    // SAFETY: reading CR4 has no side effects.
    unsafe { asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags)) };
    cr4
}

/// Switches to the kernel's address space.
///
/// # Safety
/// It must map everything in use at its current address. The first processor
/// must do this before any other one.
pub unsafe fn use_here() {
    if CR4.load(Ordering::Relaxed) == 0 {
        let cr0: u64;
        // SAFETY: reading CR0 has no side effects.
        unsafe { asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags)) };
        CR0.store(cr0 | CR0_WRITE_PROTECT, Ordering::Relaxed);
        CR4.store(read_cr4() & !CR4_GLOBAL_PAGES, Ordering::Relaxed);
    }
    // SAFETY: these settings only affect paging, and the caller promises that
    // the address space is complete.
    unsafe {
        registers::write(
            EXTENDED_FEATURES,
            registers::read(EXTENDED_FEATURES) | ENABLE_NO_EXECUTE,
        );
        registers::write(PAGE_ATTRIBUTES, MEMORY_TYPES);
        asm!(
            "mov cr3, {root}",
            // The CPU keeps pages marked global across that. Turning the
            // feature off makes it forget them too.
            "mov cr4, {cr4}",
            // Read-only pages do not bind the kernel without this.
            "mov cr0, {cr0}",
            // The screen changed its memory type, so empty the caches.
            "wbinvd",
            root = in(reg) kernel_root(),
            cr4 = in(reg) CR4.load(Ordering::Relaxed),
            cr0 = in(reg) CR0.load(Ordering::Relaxed),
            options(nostack, preserves_flags)
        );
    }
}

fn paging_levels() -> u32 {
    if read_cr4() & CR4_FIVE_LEVELS != 0 {
        5
    } else {
        4
    }
}

/// What another processor needs in CR4 to turn on paging.
pub fn first_cr4() -> u32 {
    const PHYSICAL_ADDRESS_EXTENSION: u64 = 1 << 5;
    (PHYSICAL_ADDRESS_EXTENSION | read_cr4() & CR4_FIVE_LEVELS) as u32
}

/// Prepares two pages below 4 GiB for other processors to start in. The one at
/// `code` can run code from then on, and the one at `root` becomes the top table
/// of an address space that has all of the kernel.
///
/// # Safety
/// `init` must have run, and nothing else may use the pages.
pub unsafe fn prepare_start(
    code: u64,
    root: u64,
    frames: &mut FrameAllocator,
) -> Result<(), MapError> {
    // The kernel's own address space never has code that could be changed, not
    // even for this. The one of the firmware is different anyway.
    let mut space = AddressSpace {
        root: FIRMWARE_ROOT.load(Ordering::Relaxed),
        levels: paging_levels(),
        own_pages: 0,
    };
    // SAFETY: only the firmware uses that address space, and it is not running.
    // The page for the table is free.
    unsafe {
        space.unmap(code)?;
        space.map(
            code,
            code,
            FRAME_SIZE,
            Access::Execute,
            Caching::Normal,
            frames,
        )?;
        ptr::copy_nonoverlapping(space.root as *const u64, root as *mut u64, 512);
    }
    Ok(())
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

pub fn self_test(info: &BootInfo, frames: &mut FrameAllocator) {
    use super::exceptions::{can_execute, can_read, can_write};
    use crate::util::sync::BootCell;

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
        (PROGRAMS.start, 0, page, MapError::OutOfRange),
        (PROGRAMS.end - page, 0, page, MapError::OutOfRange),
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

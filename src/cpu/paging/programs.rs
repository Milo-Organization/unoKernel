//! The address spaces of programs, and the memory in them.

use super::{
    ADDRESS, Access, AddressSpace, BORROWED, COMBINE_LARGE, COMBINE_SMALL, Caching, FOR_PROGRAMS,
    KERNEL_SPACE, MapError, Mapping, NO_EXECUTE, PRESENT, PROGRAMS, UNCACHED, WRITABLE, entry_of,
    flags, new_table,
};
use crate::abi::Error;
use crate::memory::frames::{FRAME_SIZE, Frame, FrameAllocator};
use core::arch::asm;
use core::ops::Range;
use core::ptr;

impl AddressSpace {
    /// The entry that leads to everything in `PROGRAMS`.
    pub(super) fn programs_entry(&self) -> *mut u64 {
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
        access: Access,
        frames: &mut FrameAllocator,
    ) -> Result<(), MapError> {
        if !(address | physical).is_multiple_of(FRAME_SIZE) {
            return Err(MapError::Misaligned);
        }
        if !PROGRAMS.contains(&address) {
            return Err(MapError::OutOfRange);
        }
        let entry = physical | BORROWED | flags(access, Caching::Normal, 0);
        self.set(address, 1, entry, frames)
    }

    /// Does this page belong to the program that it is in?
    pub fn owns_page(&self, address: u64) -> bool {
        self.program_entry(address)
            // SAFETY: the entry is in one of our tables.
            .is_some_and(|entry| unsafe { entry.read_volatile() } & BORROWED == 0)
    }

    /// The entry for a page of a program, if there is one.
    pub(super) fn program_entry(&self, address: u64) -> Option<*mut u64> {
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
    pub(super) fn free_until(&self, address: u64) -> Option<u64> {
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
    pub(super) fn visit_program(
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

    pub(super) fn copy_to_program(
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

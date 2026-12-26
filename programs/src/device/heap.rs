//! Memory in all sizes, for `Box`, `Vec`, `String` and so on.

use crate::device::sync::Mutex;
use crate::{Error, PAGE_SIZE, abi, call};
use core::alloc::{GlobalAlloc, Layout};
use core::ptr;

/// Parts of a page come in these sizes. Everything bigger gets whole pages.
const SMALLEST: usize = 16;
const SIZES: usize = 8;
/// Asking the kernel takes time, so programs that need much get up to this many
/// pages at once.
const MOST_AT_ONCE: usize = 64;

/// Lets a program use everything from Rust's `alloc` library:
///
/// ```ignore
/// extern crate alloc;
///
/// #[global_allocator]
/// static HEAP: uno::Heap = uno::Heap::new();
/// ```
pub struct Heap {
    free: Mutex<Free>,
}

struct Free {
    /// The first free part of each size. Each of them has the address of the next
    /// one in it.
    first: [*mut u8; SIZES],
    /// New pages that are not split yet, and how many there are.
    pages: *mut u8,
    count: usize,
    /// How many pages came from the kernel for parts so far.
    total: usize,
}

// SAFETY: nothing else uses the parts while they are free.
unsafe impl Send for Free {}

impl Default for Heap {
    fn default() -> Self {
        Self::new()
    }
}

/// Which of the sizes is big enough, or nothing if it takes whole pages.
fn size_for(layout: Layout) -> Option<usize> {
    let size = layout.size().max(layout.align()).max(SMALLEST);
    let index = (size.next_power_of_two() / SMALLEST).trailing_zeros() as usize;
    (index < SIZES).then_some(index)
}

fn add_pages(count: usize) -> Result<*mut u8, Error> {
    // SAFETY: the kernel returns new memory, which nothing else uses.
    unsafe { call(abi::ALLOCATE, [count as u64, 0, 0, 0]) }.map(|address| address as *mut u8)
}

impl Heap {
    pub const fn new() -> Self {
        Self {
            free: Mutex::new(Free {
                first: [ptr::null_mut(); SIZES],
                pages: ptr::null_mut(),
                count: 0,
                total: 0,
            }),
        }
    }
}

impl Free {
    /// A page that nothing used yet.
    fn new_page(&mut self) -> Result<*mut u8, Error> {
        if self.count == 0 {
            // Small programs stay small, and big ones do not ask all the time.
            let count = (self.total / 8).clamp(1, MOST_AT_ONCE);
            (self.pages, self.count) = match add_pages(count) {
                Ok(pages) => (pages, count),
                Err(_) => (add_pages(1)?, 1),
            };
            self.total += self.count;
        }
        let page = self.pages;
        self.count -= 1;
        // SAFETY: the pages are behind each other, and there was at least one.
        self.pages = unsafe { page.add(PAGE_SIZE) };
        Ok(page)
    }

    /// Splits a new page into free parts.
    fn fill(&mut self, index: usize) -> Result<(), Error> {
        let page = self.new_page()?;
        for offset in (0..PAGE_SIZE).step_by(SMALLEST << index) {
            // SAFETY: the page is new, and this part of it is not in use.
            unsafe { self.put_back(page.add(offset), index) };
        }
        Ok(())
    }

    /// # Safety
    /// This must be a part of that size that nothing uses.
    unsafe fn put_back(&mut self, part: *mut u8, index: usize) {
        let first = &mut self.first[index];
        // SAFETY: every part has room for an address.
        unsafe { part.cast::<*mut u8>().write(*first) };
        *first = part;
    }

    /// Takes the first free part of a size.
    fn take(&mut self, index: usize) -> Result<*mut u8, Error> {
        if self.first[index].is_null() {
            self.fill(index)?;
        }
        let part = self.first[index];
        // SAFETY: there is a free part now, with the address of the next one.
        self.first[index] = unsafe { part.cast::<*mut u8>().read() };
        Ok(part)
    }
}

// SAFETY: every part is in the list only while it is free, and has the size and
// alignment of its place in a page.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(index) = size_for(layout) else {
            if layout.align() > PAGE_SIZE {
                return ptr::null_mut();
            }
            return add_pages(layout.size().div_ceil(PAGE_SIZE)).unwrap_or(ptr::null_mut());
        };
        self.free.lock().take(index).unwrap_or(ptr::null_mut())
    }

    unsafe fn dealloc(&self, address: *mut u8, layout: Layout) {
        match size_for(layout) {
            // SAFETY: the caller promises that this came from `alloc`.
            Some(index) => unsafe { self.free.lock().put_back(address, index) },
            None => {
                let pages = layout.size().div_ceil(PAGE_SIZE) as u64;
                // SAFETY: as above, so these pages are not in use any more.
                let _ = unsafe { call(abi::RELEASE, [address as u64, pages, 0, 0]) };
            }
        }
    }
}

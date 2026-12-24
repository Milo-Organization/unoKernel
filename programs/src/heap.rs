//! Memory in all sizes, for `Box`, `Vec`, `String` and so on.

use super::{Error, PAGE_SIZE, abi, call};
use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr;

/// Parts of a page come in these sizes. Everything bigger gets whole pages.
const SMALLEST: usize = 16;
const SIZES: usize = 8;

/// Lets a program use everything from Rust's `alloc` library:
///
/// ```ignore
/// extern crate alloc;
///
/// #[global_allocator]
/// static HEAP: uno::Heap = uno::Heap::new();
/// ```
pub struct Heap {
    /// The first free part of each size. Each of them has the address of the
    /// next one in it.
    free: UnsafeCell<[*mut u8; SIZES]>,
}

// SAFETY: a program only ever does one thing at a time.
unsafe impl Sync for Heap {}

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
            free: UnsafeCell::new([ptr::null_mut(); SIZES]),
        }
    }

    /// Splits a new page into free parts.
    fn fill(&self, index: usize) -> Result<(), Error> {
        let page = add_pages(1)?;
        for offset in (0..PAGE_SIZE).step_by(SMALLEST << index) {
            // SAFETY: the page is new, and this part of it is not in use.
            unsafe { self.put_back(page.add(offset), index) };
        }
        Ok(())
    }

    /// # Safety
    /// This must be a part of that size that nothing uses.
    unsafe fn put_back(&self, part: *mut u8, index: usize) {
        // SAFETY: a program only does one thing at a time, and every part has
        // room for an address.
        unsafe {
            let first = &mut (*self.free.get())[index];
            part.cast::<*mut u8>().write(*first);
            *first = part;
        }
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
        // SAFETY: a program only does one thing at a time.
        let is_empty = unsafe { (*self.free.get())[index].is_null() };
        if is_empty && self.fill(index).is_err() {
            return ptr::null_mut();
        }
        // SAFETY: there is a free part now, with the address of the next one.
        unsafe {
            let first = &mut (*self.free.get())[index];
            let part = *first;
            *first = part.cast::<*mut u8>().read();
            part
        }
    }

    unsafe fn dealloc(&self, address: *mut u8, layout: Layout) {
        match size_for(layout) {
            // SAFETY: the caller promises that this came from `alloc`.
            Some(index) => unsafe { self.put_back(address, index) },
            None => {
                let pages = layout.size().div_ceil(PAGE_SIZE) as u64;
                // SAFETY: as above, so these pages are not in use any more.
                let _ = unsafe { call(abi::RELEASE, [address as u64, pages, 0, 0]) };
            }
        }
    }
}

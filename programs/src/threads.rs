//! Doing several things at once in a program, on all cores of the processor.

use super::sync::wait_on;
use super::{Error, PAGE_SIZE, abi, call};
use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicU32, Ordering};

/// What a thread and whoever waits for it both use. It is at the end of the
/// thread's stack.
struct Shared<F, T> {
    /// Becomes 1 once the thread does not use its memory any more.
    is_done: AtomicU32,
    action: UnsafeCell<MaybeUninit<F>>,
    result: UnsafeCell<MaybeUninit<T>>,
}

/// How big stacks are, unless something else is asked for.
const STACK_SIZE: usize = 256 * 1024;

/// A running thread. It goes on if this gets dropped, but then its stack stays in
/// memory until the program ends.
pub struct Thread<T> {
    is_done: *const AtomicU32,
    result: *const UnsafeCell<MaybeUninit<T>>,
    memory: u64,
    pages: u64,
}

// SAFETY: only whoever has this uses the result, and only when the thread is done.
unsafe impl<T: Send> Send for Thread<T> {}

/// Runs something in a new thread. If the thread panics, the program ends.
pub fn start<F, T>(action: F) -> Result<Thread<T>, Error>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    start_with_stack(STACK_SIZE, action)
}

/// The same with a stack of a certain size, in bytes.
pub fn start_with_stack<F, T>(size: usize, action: F) -> Result<Thread<T>, Error>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    const {
        assert!(align_of::<Shared<F, T>>() <= PAGE_SIZE);
    }
    let size = size
        .checked_add(size_of::<Shared<F, T>>())
        .ok_or(Error::BadArgument)?;
    // One more, which catches a stack that gets too big.
    let pages = size.div_ceil(PAGE_SIZE) as u64 + 1;
    // SAFETY: the memory is new, so nothing else uses it, and there is room for
    // everything that goes in it.
    unsafe {
        let memory = call(abi::ALLOCATE, [pages, 0, 0, 0])?;
        call(abi::PROTECT, [memory, 1, abi::access::NOTHING, 0])?;
        let end = memory + pages * PAGE_SIZE as u64;
        let align = align_of::<Shared<F, T>>().max(16) as u64;
        let place = (end - size_of::<Shared<F, T>>() as u64) / align * align;
        let shared = place as *mut Shared<F, T>;
        shared.write(Shared {
            is_done: AtomicU32::new(0),
            action: UnsafeCell::new(MaybeUninit::new(action)),
            result: UnsafeCell::new(MaybeUninit::uninit()),
        });
        // Functions expect the address to return to on the stack.
        let entry = run::<F, T> as extern "C" fn(*const Shared<F, T>) -> !;
        let arguments = [entry as usize as u64, place - 8, place, 0];
        if let Err(error) = call(abi::START_THREAD, arguments) {
            // Drops the action.
            shared.read().action.into_inner().assume_init();
            let _ = call(abi::RELEASE, [memory, pages, 0, 0]);
            return Err(error);
        }
        Ok(Thread {
            is_done: &raw const (*shared).is_done,
            result: &raw const (*shared).result,
            memory,
            pages,
        })
    }
}

/// The first function of every thread.
extern "C" fn run<F: FnOnce() -> T, T>(shared: *const Shared<F, T>) -> ! {
    // SAFETY: `start_with_stack` has put this there, and nothing else uses the
    // action. The result is only read once this is done.
    unsafe {
        let shared = &*shared;
        let action = (*shared.action.get()).assume_init_read();
        let result = action();
        (*shared.result.get()).write(result);
        let _ = call(abi::END_THREAD, [shared.is_done.as_ptr() as u64, 0, 0, 0]);
    }
    super::exit(101)
}

impl<T> Thread<T> {
    pub fn is_done(&self) -> bool {
        // SAFETY: the memory is there until `wait`.
        unsafe { &*self.is_done }.load(Ordering::Acquire) != 0
    }

    /// Waits until the thread is done, and returns its result.
    pub fn wait(self) -> T {
        while !self.is_done() {
            // SAFETY: as above.
            let _ = wait_on(unsafe { &*self.is_done }, 0, abi::FOREVER);
        }
        // SAFETY: the thread has put its result there, and does not use the
        // memory any more.
        unsafe {
            let result = (*(*self.result).get()).assume_init_read();
            let _ = call(abi::RELEASE, [self.memory, self.pages, 0, 0]);
            result
        }
    }
}

//! For things that several threads use, or programs that share memory.

use super::{Error, abi, call};
use core::cell::UnsafeCell;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicU32, Ordering};

/// Waits until another thread uses `wake`. This returns at once if there is not
/// the expected number any more, and can also return for no reason. The longest
/// time to wait is in milliseconds.
pub fn wait_on(number: &AtomicU32, expected: u32, timeout: u64) -> Result<(), Error> {
    let arguments = [number.as_ptr() as u64, expected.into(), timeout, 0];
    // SAFETY: the kernel only reads the number.
    unsafe { call(abi::WAIT_ON, arguments) }.map(|_| ())
}

/// Wakes up to `count` threads that wait for a number to change.
pub fn wake(number: &AtomicU32, count: u64) {
    // SAFETY: the kernel only needs the address.
    let _ = unsafe { call(abi::WAKE, [number.as_ptr() as u64, count, 0, 0]) };
}

const FREE: u32 = 0;
const TAKEN: u32 = 1;
/// Taken, and others are waiting.
const WANTED: u32 = 2;

/// Lets one thread at a time use something.
pub struct Mutex<T: ?Sized> {
    state: AtomicU32,
    value: UnsafeCell<T>,
}

// SAFETY: it gives out access to one thread at a time.
unsafe impl<T: ?Sized + Send> Sync for Mutex<T> {}
unsafe impl<T: ?Sized + Send> Send for Mutex<T> {}

impl<T> Mutex<T> {
    pub const fn new(value: T) -> Self {
        Self {
            state: AtomicU32::new(FREE),
            value: UnsafeCell::new(value),
        }
    }

    pub fn into_inner(self) -> T {
        self.value.into_inner()
    }
}

impl<T: ?Sized> Mutex<T> {
    fn try_state(&self, new: u32) -> bool {
        self.state
            .compare_exchange(FREE, new, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    }

    pub fn try_lock(&self) -> Option<Guard<'_, T>> {
        self.try_state(TAKEN).then_some(Guard { mutex: self })
    }

    /// Waits until no other thread uses it.
    pub fn lock(&self) -> Guard<'_, T> {
        if !self.try_state(TAKEN) {
            // It is often free again after a moment.
            for _ in 0..100 {
                core::hint::spin_loop();
                if self.try_state(TAKEN) {
                    return Guard { mutex: self };
                }
            }
            while self.state.swap(WANTED, Ordering::Acquire) != FREE {
                let _ = wait_on(&self.state, WANTED, abi::FOREVER);
            }
        }
        Guard { mutex: self }
    }
}

pub struct Guard<'a, T: ?Sized> {
    mutex: &'a Mutex<T>,
}

// SAFETY: sharing it only shares `&T`.
unsafe impl<T: ?Sized + Sync> Sync for Guard<'_, T> {}

impl<T: ?Sized> Deref for Guard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: this thread has it for itself.
        unsafe { &*self.mutex.value.get() }
    }
}

impl<T: ?Sized> DerefMut for Guard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as above.
        unsafe { &mut *self.mutex.value.get() }
    }
}

impl<T: ?Sized> Drop for Guard<'_, T> {
    fn drop(&mut self) {
        if self.mutex.state.swap(FREE, Ordering::Release) == WANTED {
            wake(&self.mutex.state, 1);
        }
    }
}

/// Lets threads wait until another one has changed something in a `Mutex`.
pub struct Condition {
    changes: AtomicU32,
}

impl Default for Condition {
    fn default() -> Self {
        Self::new()
    }
}

impl Condition {
    pub const fn new() -> Self {
        Self {
            changes: AtomicU32::new(0),
        }
    }

    /// Lets others use the mutex until one of them calls `wake_one` or
    /// `wake_all`. It can also return for no reason, so check again whether there
    /// is something to do. The longest time to wait is in milliseconds.
    pub fn wait<'a, T: ?Sized>(&self, guard: Guard<'a, T>, timeout: u64) -> Guard<'a, T> {
        let mutex = guard.mutex;
        let changes = self.changes.load(Ordering::Relaxed);
        drop(guard);
        let _ = wait_on(&self.changes, changes, timeout);
        mutex.lock()
    }

    pub fn wake_one(&self) {
        self.changes.fetch_add(1, Ordering::Relaxed);
        wake(&self.changes, 1);
    }

    pub fn wake_all(&self) {
        self.changes.fetch_add(1, Ordering::Relaxed);
        wake(&self.changes, u64::MAX);
    }
}

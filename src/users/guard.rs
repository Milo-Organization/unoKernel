//! The guard: the program that has the screen, and speaks for the kernel there. It
//! lets people sign in, and asks them if a program may have root.
//!
//! Someone types their password there, so it cannot be just any program. It has to
//! come with the system, where only root can change it, and the kernel's prompt has
//! to have started it. Without a guard, the prompt does all this itself.

use crate::abi::Error;
use crate::process::task;
use core::sync::atomic::{AtomicU64, Ordering};

/// The number of the task, or zero.
static GUARD: AtomicU64 = AtomicU64::new(0);

/// Makes the running program the guard.
pub fn start() -> Result<(), Error> {
    let is_trusted = task::origin() == (None, Some(task::prompt_id()));
    if !is_trusted || !task::has_focus() || is_there() {
        return Err(Error::NotAllowed);
    }
    // Everything that people start comes from it.
    task::clear_limits();
    GUARD.store(task::current_id(), Ordering::Relaxed);
    Ok(())
}

/// Fails if the running program is not the guard.
pub fn check() -> Result<(), Error> {
    let is_guard = GUARD.load(Ordering::Relaxed) == task::current_id();
    is_guard.then_some(()).ok_or(Error::NotAllowed)
}

pub fn is_there() -> bool {
    let id = GUARD.load(Ordering::Relaxed);
    id != 0 && task::is_running(id)
}

/// Was this program the guard? After that, there is none.
pub fn end(id: u64) -> bool {
    let result = GUARD.compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
    result.is_ok()
}

//! The mouse, for programs without windows.

pub use crate::abi::Mouse;
use crate::{Error, abi, call};

/// Waits until the mouse is not in the state any more that the program
/// knows, but not longer than a number of milliseconds.
pub fn read_within(known: Mouse, milliseconds: u64) -> Result<Mouse, Error> {
    // SAFETY: this takes no addresses.
    let code = unsafe { call(abi::READ_MOUSE, [known.to_code(), milliseconds, 0, 0]) };
    code.map(Mouse::from_code)
}

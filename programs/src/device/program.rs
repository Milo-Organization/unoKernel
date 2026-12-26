//! Programs that this one starts, and its own end.

use super::channels;
use crate::interface::screen;
use crate::{Ending, Error, abi, call};

/// Ends the program. Anything but 0 stands for a problem.
pub fn exit(code: u32) -> ! {
    // SAFETY: this takes no addresses.
    let _ = unsafe { call(abi::EXIT, [code.into(), 0, 0, 0]) };
    unreachable!()
}

/// Says whether this program handles Ctrl+C itself. It then gets `keys::TYPED_STOP`
/// for that, and is not stopped.
pub fn take_stop(does_so: bool) {
    // SAFETY: this takes no addresses. It cannot fail.
    let _ = unsafe { call(abi::TAKE_STOP, [does_so.into(), 0, 0, 0]) };
}

/// A program that this one started.
#[derive(Debug, PartialEq, Eq)]
pub struct Program(u64);

impl Program {
    /// One that the kernel has started for this program in another way.
    pub(super) fn from_id(id: u64) -> Self {
        Self(id)
    }

    pub fn start(name: &str, argument: &str) -> Result<Self, Error> {
        let arguments = [
            name.as_ptr() as u64,
            name.len() as u64,
            argument.as_ptr() as u64,
            argument.len() as u64,
        ];
        // SAFETY: the kernel only reads the texts.
        unsafe { call(abi::START, arguments) }.map(Self)
    }

    /// Starts a program that uses one end of a channel instead of the screen and
    /// the keyboard. Whoever has the other end can show its text and type for it.
    pub fn start_in(
        name: &str,
        argument: &str,
        terminal: channels::Channel,
    ) -> Result<Self, Error> {
        let info = abi::StartInfo {
            name: [name.as_ptr() as u64, name.len() as u64],
            argument: [argument.as_ptr() as u64, argument.len() as u64],
            terminal: terminal.number(),
        };
        // SAFETY: the kernel only reads all of this.
        let id = unsafe { call(abi::START_IN, [&raw const info as u64, 0, 0, 0]) }?;
        // It belongs to the other program now.
        core::mem::forget(terminal);
        Ok(Self(id))
    }

    /// For `Wait::any`, to find out when it has ended.
    pub fn ended(&self) -> screen::Wait<'_> {
        screen::Wait::new(abi::Source::PROGRAM, self.0)
    }

    /// The number that `system::tasks` has for it.
    pub fn id(&self) -> u64 {
        self.0
    }

    /// Waits until it ends. It gets the keyboard for that time, if this program
    /// has it.
    pub fn wait(self) -> Result<Ending, Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::WAIT, [self.0, 0, 0, 0]) }.map(Ending::from_code)
    }

    /// Tells it to end. `wait` still returns how it went.
    pub fn stop(&self) -> Result<(), Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::STOP, [self.0, 0, 0, 0]) }.map(|_| ())
    }
}

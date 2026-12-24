//! `print!` and `println!`, which write to the serial port and the screen.

use crate::screen::{Console, Framebuffer, PanicScreen};
use crate::{serial::Serial, sync::SpinLock};
use core::fmt::{self, Write};
use core::sync::atomic::{AtomicBool, Ordering};

static SCREEN: SpinLock<Option<Console>> = SpinLock::new(None);
static PANIC_SCREEN: SpinLock<Option<PanicScreen>> = SpinLock::new(None);
static PANICKING: AtomicBool = AtomicBool::new(false);

/// Remembers the screen for crash messages, without drawing on it yet.
///
/// # Safety
/// `framebuffer` must describe screen memory that stays mapped, and that only
/// this module draws on.
pub unsafe fn prepare_panic_screen(framebuffer: Framebuffer) {
    // SAFETY: the caller makes the same promise, and `write` only uses this
    // when the console is out of use.
    *PANIC_SCREEN.lock() = Some(unsafe { PanicScreen::new(framebuffer) });
}

/// Starts showing messages on the screen.
///
/// # Safety
/// The same as for `prepare_panic_screen`.
pub unsafe fn start_console(framebuffer: Framebuffer) {
    // SAFETY: the caller makes the same promise.
    *SCREEN.lock() = Some(unsafe { Console::new(framebuffer) });
}

/// Call this before reporting a crash the kernel will not return from.
pub fn start_panic() {
    PANICKING.store(true, Ordering::Relaxed);
}

pub fn write(args: fmt::Arguments) {
    let _ = Serial.write_fmt(args);
    // Never wait for these locks. If one is taken, this is a crash that hit
    // while drawing, and its holder will not run again.
    if let Some(mut screen) = SCREEN.try_lock()
        && let Some(console) = screen.as_mut()
    {
        let _ = console.write_fmt(args);
    } else if PANICKING.load(Ordering::Relaxed)
        && let Some(mut screen) = PANIC_SCREEN.try_lock()
        && let Some(screen) = screen.as_mut()
    {
        let _ = screen.write_fmt(args);
    }
}

pub fn clear_screen() {
    if let Some(mut screen) = SCREEN.try_lock()
        && let Some(console) = screen.as_mut()
    {
        console.clear();
    }
}

/// Shows or hides a mark where the next character goes.
pub fn show_cursor(visible: bool) {
    if let Some(mut screen) = SCREEN.try_lock()
        && let Some(console) = screen.as_mut()
    {
        console.show_cursor(visible);
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => { $crate::log::write(format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! println {
    () => { $crate::print!("\n") };
    ($($arg:tt)*) => { $crate::print!("{}\n", format_args!($($arg)*)) };
}

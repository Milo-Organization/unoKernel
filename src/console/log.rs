//! `print!` and `println!`, which write to the serial port and the screen.

use crate::console::screen::{Console, Framebuffer, PanicScreen};
use crate::{drivers::serial::Serial, util::sync::SpinLock};
use core::fmt::{self, Write};
use core::sync::atomic::{AtomicBool, Ordering};

static SCREEN: SpinLock<Option<Console>> = SpinLock::new(None);
static PANIC_SCREEN: SpinLock<Option<PanicScreen>> = SpinLock::new(None);
static PANICKING: AtomicBool = AtomicBool::new(false);
/// Is there a loading bar to move?
static SPLASHING: AtomicBool = AtomicBool::new(false);

/// What the kernel shows while it starts, unless the system has its own.
const LOGO: &[u8] = include_bytes!("../../assets/logo.png");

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

/// Covers the messages with a logo and a loading bar. `own` is the picture that
/// the system wants there. If that does not work, this says why and shows the
/// one of the kernel.
pub fn show_splash(own: Option<&[u8]>) -> Result<(), &'static str> {
    let mut screen = SCREEN.lock();
    let Some(console) = screen.as_mut() else {
        return Ok(());
    };
    let result = own.map_or(Ok(()), |own| console.show_splash(own));
    let is_shown = own.is_some() && result.is_ok() || console.show_splash(LOGO).is_ok();
    SPLASHING.store(is_shown, Ordering::Relaxed);
    result
}

pub fn is_splashing() -> bool {
    SPLASHING.load(Ordering::Relaxed)
}

/// Called by the interrupt handler of the timer, so that the bar goes on while
/// the kernel is busy.
pub fn move_bar(milliseconds: u64) {
    if is_splashing()
        && let Some(mut screen) = SCREEN.try_lock()
        && let Some(console) = screen.as_mut()
    {
        console.move_bar(milliseconds);
    }
}

/// Shows the messages again.
pub fn end_splash() {
    if SPLASHING.swap(false, Ordering::Relaxed)
        && let Some(mut screen) = SCREEN.try_lock()
        && let Some(console) = screen.as_mut()
    {
        console.end_splash();
    }
}

/// Call this before reporting a crash the kernel will not return from.
pub fn start_panic() {
    PANICKING.store(true, Ordering::Relaxed);
    end_splash();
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

/// Shows where the mouse is.
pub fn show_pointer(x: usize, y: usize) {
    if let Some(mut screen) = SCREEN.try_lock()
        && let Some(console) = screen.as_mut()
    {
        console.show_pointer(x, y);
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => { $crate::console::log::write(format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! println {
    () => { $crate::print!("\n") };
    ($($arg:tt)*) => { $crate::print!("{}\n", format_args!($($arg)*)) };
}

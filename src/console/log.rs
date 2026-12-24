//! `print!` and `println!`, which write to the serial port and the screen.

use crate::console::screen::{Console, Framebuffer, PanicScreen};
use crate::cpu::{self, processors};
use crate::drivers::pci::SharedMemory;
use crate::power::rest;
use crate::{drivers::serial::Serial, util::sync::SpinLock};
use core::fmt::{self, Write};
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

static SCREEN: SpinLock<Option<Console>> = SpinLock::new(None);
static PANIC_SCREEN: SpinLock<Option<PanicScreen>> = SpinLock::new(None);
/// The processor that reports a crash, or `NONE`.
static PANICKING: AtomicUsize = AtomicUsize::new(NONE);
const NONE: usize = usize::MAX;
/// Is there a loading bar to move?
static SPLASHING: AtomicBool = AtomicBool::new(false);
/// The program that draws on the screen, or zero.
static PAINTER: AtomicU64 = AtomicU64::new(0);

/// What was on the screen before the device rested. This never gets freed.
static SAVED: SpinLock<Option<SharedMemory>> = SpinLock::new(None);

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

/// Call this before reporting a crash the kernel will not return from. It stops
/// all other processors. If one of them is already reporting a crash, this one
/// stops instead.
pub fn start_panic() {
    let me = processors::index();
    match PANICKING.compare_exchange(NONE, me, Ordering::SeqCst, Ordering::SeqCst) {
        Ok(_) => {
            processors::stop_others();
            end_splash();
            if PAINTER.swap(0, Ordering::Relaxed) != 0
                && let Some(mut screen) = SCREEN.try_lock()
                && let Some(console) = screen.as_mut()
            {
                console.uncover();
            }
        }
        // Reporting it can crash as well.
        Err(other) if other == me => {}
        Err(_) => cpu::halt(),
    }
}

/// Has another processor crashed?
pub fn is_other_panicking() -> bool {
    let panicking = PANICKING.load(Ordering::SeqCst);
    panicking != NONE && panicking != processors::index()
}

pub fn write(args: fmt::Arguments) {
    let _ = Serial.write_fmt(args);
    if PANICKING.load(Ordering::Relaxed) == NONE {
        with_console(|console| {
            let _ = console.write_fmt(args);
        });
        return;
    }
    // Never wait for these locks now. If one is taken, the crash hit while
    // drawing, and its holder will not run again.
    if let Some(mut screen) = SCREEN.try_lock()
        && let Some(console) = screen.as_mut()
    {
        let _ = console.write_fmt(args);
    } else if let Some(mut screen) = PANIC_SCREEN.try_lock()
        && let Some(screen) = screen.as_mut()
    {
        let _ = screen.write_fmt(args);
    }
}

/// Waits for the screen. Only interrupt handlers and the processor that runs the
/// kernel use it, so that never takes long.
fn with_console(action: impl FnOnce(&mut Console)) {
    if let Some(console) = SCREEN.lock().as_mut() {
        action(console);
    }
}

/// Draws a part of a row for a program, which covers the text from then on.
/// Returns whether there is a screen.
pub fn draw_row(painter: u64, x: usize, y: usize, pixels: &[u32]) -> bool {
    let mut screen = SCREEN.lock();
    let Some(console) = screen.as_mut() else {
        return false;
    };
    if PAINTER.swap(painter, Ordering::Relaxed) != painter {
        console.cover();
    }
    console.draw_row(x, y, pixels);
    true
}

/// Shows the text again, if this program has covered it.
pub fn leave_screen(painter: u64) {
    let result = PAINTER.compare_exchange(painter, 0, Ordering::Relaxed, Ordering::Relaxed);
    if result.is_ok() {
        with_console(Console::uncover);
    }
}

/// Makes the screen black, and remembers what was there. Without enough memory
/// for that, it stays as it is.
pub fn darken() {
    let mut saved = SAVED.lock();
    let mut screen = SCREEN.lock();
    let Some(console) = screen.as_mut() else {
        return;
    };
    if saved.is_none() {
        *saved = SharedMemory::new_block(console.bytes()).ok();
    }
    if let Some(saved) = saved.as_ref() {
        console.darken(saved);
    }
}

pub fn brighten() {
    let saved = SAVED.lock();
    if let Some(saved) = saved.as_ref() {
        with_console(|console| console.brighten(saved));
    }
}

pub fn clear_screen() {
    with_console(Console::clear);
}

/// Shows or hides a mark where the next character goes.
pub fn show_cursor(visible: bool) {
    if rest::is_resting() {
        return;
    }
    with_console(|console| console.show_cursor(visible));
}

/// Shows where the mouse is.
pub fn show_pointer(x: usize, y: usize) {
    with_console(|console| console.show_pointer(x, y));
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

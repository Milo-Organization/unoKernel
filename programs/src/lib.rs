//! Lets programs talk to unoKernel.
//!
//! ```ignore
//! #![no_std]
//! #![no_main]
//!
//! uno::program!(main);
//!
//! fn main(argument: &str) {
//!     uno::println!("Hello, {argument}!");
//! }
//! ```
//!
//! Build it with `--target x86_64-unknown-none`, and put the file in the
//! `programs` folder of the disk that the kernel starts from.

#![no_std]

use uno_shared::font;
pub use uno_shared::{abi, png};

mod device;
mod graphics;
mod interface;
mod processor;
pub mod tls;

pub use abi::{BLOCK_SIZE, Ending, Error, FOREVER, PAGE_SIZE};
pub use device::clock::{sleep, time, uptime};
pub use device::heap::Heap;
pub use device::memory::{allocate, fill_with_random, memory, random_number};
pub use device::program::{Program, exit, take_stop};
pub use device::{
    calendar, channels, files, network, sound, sync, system, tailscale, threads, users,
};
pub use graphics::{color, drawing, icons, outline, qr_code, shapes, status_icons, text};
pub use interface::console::{Output, clear_screen, read_key, read_key_within, read_line};
pub use interface::screen::screen_size;
pub use interface::{keys, motion, mouse, screen, widgets, windows};
pub use processor::rows;

use core::arch::asm;

/// Makes a system call.
///
/// # Safety
/// The arguments must be right for the call. The kernel checks that addresses
/// belong to this program, but not that Rust allows using them.
pub unsafe fn call(number: u64, arguments: [u64; 4]) -> Result<u64, Error> {
    let result: i64;
    let [a, b, c, d] = arguments;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") number => result,
            in("rdi") a,
            in("rsi") b,
            in("rdx") c,
            in("r10") d,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
    }
    u64::try_from(result).map_err(|_| Error::from_code(result))
}

/// Makes a function the start of the program. It gets the argument that the
/// program was started with, and the program ends with code 0 when it returns.
#[macro_export]
macro_rules! program {
    ($main:path) => {
        #[unsafe(no_mangle)]
        extern "C" fn _start(argument: *const u8, length: usize) -> ! {
            // SAFETY: the kernel puts a text there, which nothing changes.
            let argument = unsafe { ::core::slice::from_raw_parts(argument, length) };
            let main: fn(&'static str) = $main;
            main(::core::str::from_utf8(argument).unwrap_or(""));
            $crate::exit(0)
        }
    };
}

/// Makes a system call that starts with a text.
fn call_with_text(number: u64, text: &str, c: u64, d: u64) -> Result<u64, Error> {
    let arguments = [text.as_ptr() as u64, text.len() as u64, c, d];
    // SAFETY: the kernel only reads the text. The callers in this file only pass
    // on addresses of buffers that fit.
    unsafe { call(number, arguments) }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("{info}");
    exit(101)
}

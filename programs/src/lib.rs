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

#[path = "../../src/abi.rs"]
pub mod abi;

pub use abi::{BLOCK_SIZE, Ending, Error, PAGE_SIZE};

use core::arch::asm;
use core::fmt;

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

/// Ends the program. Anything but 0 stands for a problem.
pub fn exit(code: u32) -> ! {
    // SAFETY: this takes no addresses.
    let _ = unsafe { call(abi::EXIT, [code.into(), 0, 0, 0]) };
    unreachable!()
}

/// Shows text. `print!` and `println!` are easier to use.
pub struct Output;

impl fmt::Write for Output {
    fn write_str(&mut self, mut text: &str) -> fmt::Result {
        while !text.is_empty() {
            let (address, length) = (text.as_ptr() as u64, text.len() as u64);
            // SAFETY: the kernel only reads the text.
            let shown = unsafe { call(abi::WRITE, [address, length, 0, 0]) };
            text = text
                .get(shown.map_err(|_| fmt::Error)? as usize..)
                .unwrap_or("");
        }
        Ok(())
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        use ::core::fmt::Write;
        let _ = ::core::write!($crate::Output, $($arg)*);
    }};
}

#[macro_export]
macro_rules! println {
    () => { $crate::print!("\n") };
    ($($arg:tt)*) => { $crate::print!("{}\n", ::core::format_args!($($arg)*)) };
}

pub fn clear_screen() {
    // SAFETY: this takes no addresses.
    let _ = unsafe { call(abi::CLEAR, [0; 4]) };
}

/// Waits for a key. Backspace is `'\u{8}'` and Enter is `'\n'`.
pub fn read_key() -> char {
    loop {
        if let Some(key) = read_key_within(abi::FOREVER) {
            return key;
        }
    }
}

/// Waits for a key, but not longer than a number of milliseconds.
pub fn read_key_within(milliseconds: u64) -> Option<char> {
    // SAFETY: this takes no addresses.
    let key = unsafe { call(abi::READ_KEY, [milliseconds, 0, 0, 0]) }.ok()?;
    char::from_u32(key as u32)
}

/// Lets someone type a line, and shows it. Returns the part of the buffer that
/// it fills.
pub fn read_line(buffer: &mut [u8]) -> &str {
    let mut length = 0;
    loop {
        match read_key() {
            '\n' => break,
            '\u{8}' if length > 0 => {
                length -= 1;
                print!("\u{8}");
            }
            // Keyboards only type ASCII so far.
            key if (' '..='~').contains(&key) && length < buffer.len() => {
                buffer[length] = key as u8;
                length += 1;
                print!("{key}");
            }
            _ => {}
        }
    }
    println!();
    str::from_utf8(&buffer[..length]).unwrap_or("")
}

/// How long the kernel has been running, in milliseconds.
pub fn uptime() -> u64 {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::UPTIME, [0; 4]) }.unwrap_or(0)
}

/// The time on the device's clock, in seconds since the start of 1970. The
/// device does not say which time zone that is in.
pub fn time() -> Result<u64, Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::TIME, [0; 4]) }
}

pub fn sleep(milliseconds: u64) {
    // SAFETY: this takes no addresses.
    let _ = unsafe { call(abi::SLEEP, [milliseconds, 0, 0, 0]) };
}

/// Adds memory, filled with zeros. It is there until the program ends.
pub fn allocate(pages: usize) -> Result<&'static mut [u8], Error> {
    // SAFETY: the kernel returns new memory, which nothing else uses.
    unsafe {
        let start = call(abi::ALLOCATE, [pages as u64, 0, 0, 0])?;
        Ok(core::slice::from_raw_parts_mut(
            start as *mut u8,
            pages * PAGE_SIZE,
        ))
    }
}

/// A program that this one started.
#[derive(Debug, PartialEq, Eq)]
pub struct Program(u64);

impl Program {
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

/// A place for data that is still there after the device was off. All programs
/// share it, and it has no structure of its own, only numbered blocks.
pub mod storage {
    use super::{BLOCK_SIZE, Error, abi, call};

    /// The number of blocks.
    pub fn size() -> Result<u64, Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::STORAGE_SIZE, [0; 4]) }
    }

    pub fn read(block: u64, buffer: &mut [u8; BLOCK_SIZE]) -> Result<(), Error> {
        let address = buffer.as_mut_ptr() as u64;
        // SAFETY: the buffer has the size that the kernel writes.
        unsafe { call(abi::STORAGE_READ, [block, address, 0, 0]) }.map(|_| ())
    }

    /// Writes a block. It is safe from a loss of power when this returns.
    pub fn write(block: u64, data: &[u8; BLOCK_SIZE]) -> Result<(), Error> {
        let address = data.as_ptr() as u64;
        // SAFETY: the kernel only reads the data.
        unsafe { call(abi::STORAGE_WRITE, [block, address, 0, 0]) }.map(|_| ())
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("{info}");
    exit(101)
}

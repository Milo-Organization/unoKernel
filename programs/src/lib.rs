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

pub mod calendar;
pub mod channels;
#[expect(dead_code, reason = "the kernel needs more of it")]
#[path = "../../src/util/checksum.rs"]
mod checksum;
pub mod color;
pub mod drawing;
#[path = "../../src/console/screen/font.rs"]
mod font;
mod heap;
pub mod icons;
pub mod keys;
pub mod motion;
pub mod outline;
#[path = "../../src/util/png.rs"]
pub mod png;
pub mod qr_code;
pub mod screen;
pub mod shapes;
pub mod status_icons;
pub mod sync;
pub mod system;
pub mod tailscale;
pub mod text;
pub mod threads;
pub mod tls;
pub mod users;
pub mod widgets;
pub mod windows;

pub use abi::{BLOCK_SIZE, Ending, Error, FOREVER, PAGE_SIZE};
pub use heap::Heap;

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

/// Waits for a key. Backspace is `'\u{8}'` and Enter is `'\n'`. The program ends
/// if nobody can type anything any more, because its window is gone.
pub fn read_key() -> char {
    // SAFETY: this takes no addresses.
    let key = unsafe { call(abi::READ_KEY, [FOREVER, 0, 0, 0]) };
    match key.map(|key| char::from_u32(key as u32)) {
        Ok(key) => key.unwrap_or(char::REPLACEMENT_CHARACTER),
        Err(_) => exit(0),
    }
}

/// Waits for a key, but not longer than a number of milliseconds.
pub fn read_key_within(milliseconds: u64) -> Option<char> {
    // SAFETY: this takes no addresses.
    let key = unsafe { call(abi::READ_KEY, [milliseconds, 0, 0, 0]) }.ok()?;
    char::from_u32(key as u32)
}

/// Says whether this program handles Ctrl+C itself. It then gets `keys::TYPED_STOP`
/// for that, and is not stopped.
pub fn take_stop(does_so: bool) {
    // SAFETY: this takes no addresses. It cannot fail.
    let _ = unsafe { call(abi::TAKE_STOP, [does_so.into(), 0, 0, 0]) };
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

/// Adds memory, filled with zeros. It is there until the program ends. `Heap` can
/// also give memory back.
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

/// Fills a buffer with random numbers that nobody can guess.
pub fn fill_with_random(buffer: &mut [u8]) {
    let arguments = [buffer.as_mut_ptr() as u64, buffer.len() as u64, 0, 0];
    // SAFETY: the buffer has this length.
    let result = unsafe { call(abi::RANDOM, arguments) };
    // Going on would mean using keys that anyone can guess.
    assert!(result.is_ok(), "there are no random numbers");
}

pub fn random_number() -> u64 {
    let mut bytes = [0; 8];
    fill_with_random(&mut bytes);
    u64::from_le_bytes(bytes)
}

/// The size of the device's memory, and how much of that is free, in bytes.
pub fn memory() -> (u64, u64) {
    // SAFETY: this takes no addresses.
    let get = |what| unsafe { call(abi::MEMORY, [what, 0, 0, 0]) }.unwrap_or(0);
    (get(0), get(1))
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

/// Makes a system call that starts with a text.
fn call_with_text(number: u64, text: &str, c: u64, d: u64) -> Result<u64, Error> {
    let arguments = [text.as_ptr() as u64, text.len() as u64, c, d];
    // SAFETY: the kernel only reads the text. The callers in this file only pass
    // on addresses of buffers that fit.
    unsafe { call(number, arguments) }
}

/// Files and folders, which are still there after the device was off.
///
/// Paths have slashes between their parts. They start at the current folder, or
/// at the top if there is a slash in front. Capital letters do not matter.
pub mod files {
    use super::abi::{self, END, Transfer};
    pub use super::abi::{FileInfo, MAX_NAME, MAX_PATH};
    use super::{Error, call, call_with_text};

    fn transfer(
        number: u64,
        path: &str,
        offset: u64,
        address: u64,
        length: usize,
    ) -> Result<usize, Error> {
        let transfer = Transfer {
            path: [path.as_ptr() as u64, path.len() as u64],
            offset,
            data: [address, length as u64],
        };
        // SAFETY: the callers pass on a buffer with this length, which they may
        // change if the kernel does that.
        let count = unsafe { call(number, [&raw const transfer as u64, 0, 0, 0]) }?;
        Ok(count as usize)
    }

    /// Reads from an offset in a file until the buffer is full or the file ends.
    /// Returns how much that was.
    pub fn read(path: &str, offset: u64, buffer: &mut [u8]) -> Result<usize, Error> {
        let address = buffer.as_mut_ptr() as u64;
        transfer(abi::READ_FILE, path, offset, address, buffer.len())
    }

    /// Gives a file new contents, or makes it. If the power fails in the middle,
    /// all of the old contents are still there.
    pub fn write(path: &str, data: &[u8]) -> Result<(), Error> {
        let address = data.as_ptr() as u64;
        transfer(abi::REPLACE_FILE, path, 0, address, data.len()).map(|_| ())
    }

    /// Writes to a part of a file, which can get longer.
    pub fn write_at(path: &str, offset: u64, data: &[u8]) -> Result<(), Error> {
        let address = data.as_ptr() as u64;
        transfer(abi::WRITE_FILE, path, offset, address, data.len()).map(|_| ())
    }

    /// Adds something at the end of a file.
    pub fn append(path: &str, data: &[u8]) -> Result<(), Error> {
        write_at(path, END, data)
    }

    pub fn make_folder(path: &str) -> Result<(), Error> {
        call_with_text(abi::MAKE_FOLDER, path, 0, 0).map(|_| ())
    }

    /// Deletes a file or an empty folder.
    pub fn remove(path: &str) -> Result<(), Error> {
        call_with_text(abi::REMOVE, path, 0, 0).map(|_| ())
    }

    /// Moves a file or folder, or gives it another name.
    pub fn move_to(from: &str, to: &str) -> Result<(), Error> {
        call_with_text(abi::MOVE, from, to.as_ptr() as u64, to.len() as u64).map(|_| ())
    }

    pub fn describe(path: &str) -> Result<FileInfo, Error> {
        let mut info = FileInfo::EMPTY;
        call_with_text(abi::DESCRIBE, path, &raw mut info as u64, 0)?;
        Ok(info)
    }

    /// Goes through everything in a folder, in no special order. It ends after
    /// the first error.
    pub fn list(path: &str) -> List<'_> {
        List {
            path,
            next: Some(0),
        }
    }

    pub struct List<'a> {
        path: &'a str,
        next: Option<u64>,
    }

    impl Iterator for List<'_> {
        type Item = Result<FileInfo, Error>;

        fn next(&mut self) -> Option<Self::Item> {
            let place = self.next.take()?;
            let mut info = FileInfo::EMPTY;
            match call_with_text(abi::LIST, self.path, &raw mut info as u64, place) {
                Ok(0) => None,
                Ok(next) => {
                    self.next = Some(next);
                    Some(Ok(info))
                }
                Err(error) => Some(Err(error)),
            }
        }
    }

    /// Changes the folder where paths start.
    pub fn set_folder(path: &str) -> Result<(), Error> {
        call_with_text(abi::SET_FOLDER, path, 0, 0).map(|_| ())
    }

    /// The path of the current folder.
    pub fn folder(buffer: &mut [u8; MAX_PATH]) -> &str {
        let arguments = [buffer.as_mut_ptr() as u64, MAX_PATH as u64, 0, 0];
        // SAFETY: the buffer has this size.
        let length = unsafe { call(abi::GET_FOLDER, arguments) }.unwrap_or(0);
        str::from_utf8(&buffer[..length as usize]).unwrap_or("/")
    }

    /// How much room the kernel's own disk has, and how much of that is free, in
    /// bytes.
    pub fn space() -> Result<(u64, u64), Error> {
        space_at("/")
    }

    /// The same for the disk that a path is on.
    pub fn space_at(path: &str) -> Result<(u64, u64), Error> {
        let (address, length) = (path.as_ptr() as u64, path.len() as u64);
        // SAFETY: the text stays there until the calls return.
        let get = |which| unsafe { call(abi::SPACE, [which, address, length, 0]) };
        Ok((get(0)?, get(1)?))
    }
}

pub mod sound {
    use super::{Error, abi, call};

    /// How many samples there are in a second.
    pub const RATE: u32 = 48_000;
    /// For the left and the right speaker.
    pub type Sample = [i16; 2];

    /// Plays samples after everything that this program has played before.
    /// Returns when all of them are on their way, but not heard yet.
    pub fn play(samples: &[Sample]) -> Result<(), Error> {
        let arguments = [samples.as_ptr() as u64, samples.len() as u64, 0, 0];
        // SAFETY: the kernel only reads the samples.
        unsafe { call(abi::PLAY, arguments) }.map(|_| ())
    }

    /// How loud everything is, up to 100.
    pub fn volume() -> Result<u8, Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::VOLUME, [abi::FOREVER, 0, 0, 0]) }.map(|volume| volume as u8)
    }

    pub fn set_volume(volume: u8) -> Result<(), Error> {
        // SAFETY: as above.
        unsafe { call(abi::VOLUME, [volume.into(), 0, 0, 0]) }.map(|_| ())
    }
}

pub mod mouse {
    pub use super::abi::Mouse;
    use super::{Error, abi, call};

    /// Waits until the mouse is not in the state any more that the program
    /// knows, but not longer than a number of milliseconds.
    pub fn read_within(known: Mouse, milliseconds: u64) -> Result<Mouse, Error> {
        // SAFETY: this takes no addresses.
        let code = unsafe { call(abi::READ_MOUSE, [known.to_code(), milliseconds, 0, 0]) };
        code.map(Mouse::from_code)
    }
}

/// The width and height of the screen, in pixels.
pub fn screen_size() -> (u32, u32) {
    // SAFETY: this takes no addresses.
    let size = unsafe { call(abi::SCREEN_SIZE, [0; 4]) }.unwrap_or(0);
    ((size >> 16) as u32, (size & 0xFFFF) as u32)
}

pub mod network {
    use super::{Error, abi, call, call_with_text};
    pub use core::net::Ipv4Addr;

    /// Asks another device for an answer. Returns how long it took, in
    /// microseconds. The longest time to wait is in milliseconds.
    pub fn ping(address: Ipv4Addr, timeout: u64) -> Result<u64, Error> {
        // SAFETY: this takes no addresses of memory.
        unsafe { call(abi::PING, [address.to_bits().into(), timeout, 0, 0]) }
    }

    /// Finds the address of a name. Addresses written as text work as well.
    pub fn look_up(name: &str) -> Result<Ipv4Addr, Error> {
        call_with_text(abi::LOOK_UP, name, 0, 0).map(|address| (address as u32).into())
    }

    /// The address of this device.
    pub fn own_address() -> Result<Ipv4Addr, Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::OWN_ADDRESS, [0; 4]) }.map(|address| (address as u32).into())
    }

    /// Packets for certain addresses that come to this program instead of a network
    /// card. They end when it gets dropped. Opening one takes root.
    #[derive(Debug, PartialEq, Eq)]
    pub struct Tunnel(u64);

    impl Tunnel {
        /// This device has the address, and all others have the first `length` bits of
        /// it in common. The name server is in there as well, and gets asked for names
        /// that end with a dot and `names`, or that have no dot.
        pub fn new(
            address: Ipv4Addr,
            length: u32,
            name_server: Ipv4Addr,
            names: &str,
        ) -> Result<Self, Error> {
            let mut info = abi::TunnelInfo {
                address: address.to_bits(),
                length,
                name_server: name_server.to_bits(),
                names_length: names.len() as u32,
                names: [0; 64],
            };
            let place = info.names.get_mut(..names.len()).ok_or(Error::BadName)?;
            place.copy_from_slice(names.as_bytes());
            // SAFETY: the kernel only reads this.
            unsafe { call(abi::OPEN_TUNNEL, [&raw const info as u64, 0, 0, 0]) }.map(Self)
        }

        /// Brings an IPv4 packet to this device, as if a network card had got it.
        pub fn bring(&self, packet: &[u8]) -> Result<(), Error> {
            let arguments = [self.0, 0, packet.as_ptr() as u64, packet.len() as u64];
            // SAFETY: the kernel only reads the packet.
            unsafe { call(abi::SEND_MESSAGE, arguments) }.map(|_| ())
        }

        /// Waits for an IPv4 packet that this device sends, but not longer than a
        /// number of milliseconds, and returns its length. The buffer should have room
        /// for `abi::MAX_MESSAGE` bytes.
        pub fn take(&self, buffer: &mut [u8], timeout: u64) -> Result<usize, Error> {
            let address = buffer.as_mut_ptr() as u64;
            let arguments = [self.0, address, buffer.len() as u64, timeout];
            // SAFETY: the buffer has this length.
            let code = unsafe { call(abi::RECEIVE_MESSAGE, arguments) }?;
            Ok((code >> 48) as usize)
        }

        /// For `Wait::any`, to find out when there is a packet.
        pub fn input(&self) -> super::screen::Wait<'_> {
            super::screen::Wait::new(abi::Source::CONNECTION, self.0)
        }
    }

    impl Drop for Tunnel {
        fn drop(&mut self) {
            close(self.0);
        }
    }

    /// An address, and a port there.
    pub type Place = (Ipv4Addr, u16);

    fn to_code((address, port): Place) -> u64 {
        u64::from(address.to_bits()) << 16 | u64::from(port)
    }

    fn from_code(code: u64) -> Place {
        (((code >> 16) as u32).into(), code as u16)
    }

    fn close(number: u64) {
        // SAFETY: this takes no addresses.
        let _ = unsafe { call(abi::CLOSE, [number, 0, 0, 0]) };
    }

    /// A connection to a program on another device, or on this one. Everything
    /// arrives in the right order, or not at all. It ends when it gets dropped,
    /// and what was sent before that still arrives.
    #[derive(Debug, PartialEq, Eq)]
    pub struct Connection(u64);

    impl Connection {
        /// For `Wait::any`, to find out when there is something to receive.
        pub fn input(&self) -> super::screen::Wait<'_> {
            super::screen::Wait::new(abi::Source::CONNECTION, self.0)
        }

        /// The longest time to wait is in milliseconds.
        pub fn new((address, port): Place, timeout: u64) -> Result<Self, Error> {
            let arguments = [address.to_bits().into(), port.into(), timeout, 0];
            // SAFETY: this takes no addresses of memory.
            unsafe { call(abi::CONNECT, arguments) }.map(Self)
        }

        /// Returns when all of the data is on its way.
        pub fn send(&self, mut data: &[u8]) -> Result<(), Error> {
            while !data.is_empty() {
                let arguments = [self.0, data.as_ptr() as u64, data.len() as u64, 0];
                // SAFETY: the kernel only reads the data.
                let count = unsafe { call(abi::SEND, arguments) }?;
                data = data.get(count as usize..).unwrap_or(&[]);
            }
            Ok(())
        }

        /// Waits until there is some data, but not longer than a number of
        /// milliseconds. Returns how much there was. Zero means that the other
        /// end has nothing more to send.
        pub fn receive(&self, buffer: &mut [u8], timeout: u64) -> Result<usize, Error> {
            let address = buffer.as_mut_ptr() as u64;
            let arguments = [self.0, address, buffer.len() as u64, timeout];
            // SAFETY: the buffer has this length.
            unsafe { call(abi::RECEIVE, arguments) }.map(|count| count as usize)
        }

        pub fn other_end(&self) -> Result<Place, Error> {
            // SAFETY: this takes no addresses.
            unsafe { call(abi::OTHER_END, [self.0, 0, 0, 0]) }.map(from_code)
        }
    }

    impl core::fmt::Write for &Connection {
        fn write_str(&mut self, text: &str) -> core::fmt::Result {
            self.send(text.as_bytes()).map_err(|_| core::fmt::Error)
        }
    }

    impl Drop for Connection {
        fn drop(&mut self) {
            close(self.0);
        }
    }

    /// Lets other devices connect to a port of this one.
    #[derive(Debug, PartialEq, Eq)]
    pub struct Listener(u64);

    impl Listener {
        pub fn new(port: u16) -> Result<Self, Error> {
            // SAFETY: this takes no addresses.
            unsafe { call(abi::LISTEN, [port.into(), 0, 0, 0]) }.map(Self)
        }

        /// Waits until someone connects, but not longer than a number of
        /// milliseconds.
        pub fn accept(&self, timeout: u64) -> Result<Connection, Error> {
            // SAFETY: this takes no addresses.
            unsafe { call(abi::ACCEPT, [self.0, timeout, 0, 0]) }.map(Connection)
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            close(self.0);
        }
    }

    /// Sends and receives single messages with the protocol UDP. They can get
    /// lost, or arrive in a different order.
    #[derive(Debug, PartialEq, Eq)]
    pub struct Port {
        id: u64,
        number: u16,
    }

    impl Port {
        /// Opens a port, or any that is free for 0.
        pub fn new(number: u16) -> Result<Self, Error> {
            // SAFETY: this takes no addresses.
            let code = unsafe { call(abi::OPEN_PORT, [number.into(), 0, 0, 0]) }?;
            Ok(Self {
                id: code >> 16,
                number: code as u16,
            })
        }

        pub fn number(&self) -> u16 {
            self.number
        }

        /// For `Wait::any`, to find out when there is a message.
        pub fn input(&self) -> super::screen::Wait<'_> {
            super::screen::Wait::new(abi::Source::CONNECTION, self.id)
        }

        /// The message can have up to `abi::MAX_MESSAGE` bytes.
        pub fn send(&self, to: Place, message: &[u8]) -> Result<(), Error> {
            let address = message.as_ptr() as u64;
            let arguments = [self.id, to_code(to), address, message.len() as u64];
            // SAFETY: the kernel only reads the message.
            unsafe { call(abi::SEND_MESSAGE, arguments) }.map(|_| ())
        }

        /// Waits for a message, but not longer than a number of milliseconds.
        /// Returns its length and where it came from. What does not fit into the
        /// buffer is lost.
        pub fn receive(&self, buffer: &mut [u8], timeout: u64) -> Result<(usize, Place), Error> {
            let address = buffer.as_mut_ptr() as u64;
            let arguments = [self.id, address, buffer.len() as u64, timeout];
            // SAFETY: the buffer has this length.
            let code = unsafe { call(abi::RECEIVE_MESSAGE, arguments) }?;
            Ok(((code >> 48) as usize, from_code(code)))
        }
    }

    impl Drop for Port {
        fn drop(&mut self) {
            close(self.id);
        }
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("{info}");
    exit(101)
}

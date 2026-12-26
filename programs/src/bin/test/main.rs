//! Used by the kernel's self tests. Without an argument it tries every system
//! call. With one, it does something that has to end in a certain way.

#![no_std]
#![no_main]

extern crate alloc;

mod letters;
mod limits;
mod together;

use core::arch::asm;
use core::hint::black_box;
use core::sync::atomic::AtomicU64;
use uno::files::{self, MAX_PATH};
use uno::mouse::{self, Mouse};
use uno::network::{self, Connection, Ipv4Addr, Listener, Port};
use uno::{Ending, Error, PAGE_SIZE, Program, abi, call, sound};

uno::program!(main);

#[global_allocator]
static HEAP: uno::Heap = uno::Heap::new();

static DATA: AtomicU64 = AtomicU64::new(0xC3C3_C3C3_C3C3_C3C3); // "return"
static TEXTS: [&str; 2] = ["these need", "relocations"];

fn main(argument: &str) {
    // SAFETY: none of this is safe, which is the point. The kernel has to stop
    // the program.
    unsafe {
        match argument {
            "" => return test_everything(),
            "exit" => uno::exit(7),
            "sleep" => uno::sleep(u64::MAX),
            "forever" => loop {
                core::hint::spin_loop();
            },
            "check folder" => {
                let length = files::read("folder/moved", 4000, &mut [0; 5]);
                uno::exit(length.map_or(1, |length| length as u32));
            }
            "echo" => together::echo(false),
            "echo stop" => together::echo(true),
            "say" => return uno::print!("said"),
            "stack" => uno::exit(together::use_much_stack()),
            "user" => return limits::as_user(),
            "nobody" => return limits::as_nobody(),
            "background" => return limits::in_background(),
            "root" => return limits::as_root(),
            "sudo" => return limits::with_sudo(),
            "sudo-start" => return limits::start_with_sudo(),
            "sudo-often" => return limits::ask_often(),
            "sudo-nobody" => return limits::ask_nobody(),
            "limited" => return limits::as_limited(),
            "limited-root" => return limits::as_limited_root(),
            "thread-exit" => together::exit_from_thread(),
            "thread-crash" => together::crash_in_thread(),
            "thread-overflow" => together::overflow_in_thread(),
            "use-released" => together::use_released_memory(),
            "use-detached" => together::use_detached_memory(),
            _ if argument.starts_with("shared ") => {
                return together::use_shared(&argument[7..]);
            }
            "argument test" => uno::exit(argument.len() as u32),
            "read-null" => read(0),
            // The kernel stays below 4 GiB, where 1 MiB is always memory.
            "read-kernel" => read(0x10_0000),
            "write-kernel" => (0x10_0000 as *mut u8).write_volatile(1),
            "write-code" => (main as *const () as *mut u8).write_volatile(1),
            "run-data" => run(DATA.as_ptr() as u64),
            "run-stack" => run(black_box(&[0xC3C3_C3C3u32; 4]).as_ptr() as u64),
            "use-port" => asm!("out 0x80, al", in("al") 0u8),
            "stop-interrupts" => asm!("cli"),
            "halt" => asm!("hlt"),
            "write-letters" => letters::write(),
            "read-tables" => asm!("mov {}, cr3", out(reg) _),
            "breakpoint" => asm!("int3"),
            "invalid" => asm!("ud2"),
            "return" => run(0),
            "overflow" => _ = overflow(0),
            _ => {}
        }
    }
    uno::exit(99);
}

unsafe fn read(address: u64) {
    // Going through assembly keeps the compiler from having opinions about it.
    unsafe { asm!("mov al, [{}]", in(reg) address, out("al") _) };
}

unsafe fn run(address: u64) {
    unsafe { asm!("call {}", in(reg) address, clobber_abi("C")) };
}

#[inline(never)]
#[allow(unconditional_recursion)]
pub fn overflow(depth: u64) -> u64 {
    let filler = black_box([depth; 64]);
    overflow(depth + 1) + filler[0]
}

/// Passes numbers that make no sense for the call.
pub fn try_call(number: u64, arguments: [u64; 4]) -> Result<u64, Error> {
    // SAFETY: the kernel has to refuse these.
    unsafe { call(number, arguments) }
}

fn test_everything() {
    assert_eq!(black_box(&TEXTS).join(), "these need relocations".len());
    test_registers();
    test_memory();
    test_heap();
    uno::tls::self_test();
    test_bad_arguments();
    test_programs();
    test_files();
    test_devices();
    letters::test();
    together::test();

    let start = uno::uptime();
    uno::sleep(50);
    let slept = uno::uptime() - start;
    assert!((50..200).contains(&slept), "slept for {slept}");
    // 2026 to 2100.
    let time = uno::time().expect("there is a clock");
    assert!((1_767_225_600..4_102_444_800).contains(&time), "{time}");
    assert_eq!(uno::read_key_within(0), None);
    assert_eq!(uno::read_key_within(20), None);
}

trait Join {
    fn join(&self) -> usize;
}

impl Join for [&str; 2] {
    fn join(&self) -> usize {
        self[0].len() + 1 + self[1].len()
    }
}

/// Other programs run in between, and must not change anything here.
fn test_registers() {
    let other = Program::start("test", "forever").expect("it can start");
    for round in 0..5u64 {
        let (mut a, mut b, mut c) = (round, !round, round << 32);
        let (mut low, mut high): (u64, u64);
        // SAFETY: this only uses registers.
        unsafe {
            asm!(
                "movq xmm0, {a}",
                "movq xmm15, {b}",
                "mov rax, 6", // sleep
                "mov rdi, 20",
                "syscall",
                "movq {low}, xmm0",
                "movq {high}, xmm15",
                a = inout(reg) a,
                b = inout(reg) b,
                low = out(reg) low,
                high = out(reg) high,
                inout("r15") c,
                out("rax") _, out("rdi") _, out("rcx") _, out("r11") _,
                out("xmm0") _, out("xmm15") _,
            );
        }
        assert_eq!((a, b, c), (round, !round, round << 32));
        assert_eq!((low, high), (round, !round));
        (a, b, c) = (0, 0, 0);
        black_box((a, b, c));
        (low, high) = (0, 0);
        black_box((low, high));
    }
    other.stop().expect("it is running");
    assert_eq!(other.wait(), Ok(Ending::Stopped));
}

fn test_memory() {
    let first = uno::allocate(3).expect("there is memory");
    assert_eq!(first.len(), 3 * PAGE_SIZE);
    assert!(first.iter().all(|&byte| byte == 0));
    first.fill(1);
    let second = uno::allocate(1).expect("there is memory");
    assert!(second.iter().all(|&byte| byte == 0));
    second.fill(2);
    assert!(first.iter().all(|&byte| byte == 1));
    assert_eq!(try_call(abi::ALLOCATE, [0; 4]), Err(Error::BadArgument));
    let result = try_call(abi::ALLOCATE, [u64::MAX, 0, 0, 0]);
    assert_eq!(result, Err(Error::BadArgument));
    let result = try_call(abi::ALLOCATE, [1 << 25, 0, 0, 0]);
    assert_eq!(result, Err(Error::OutOfMemory));

    let (total, free) = uno::memory();
    assert!(0 < free && free < total);
    let start = second.as_ptr() as u64;
    let release = |address, pages| try_call(abi::RELEASE, [address, pages, 0, 0]);
    for (address, pages, error) in [
        (start, 0, Error::BadArgument),
        (start + 8, 1, Error::BadArgument),
        (start, u64::MAX, Error::BadArgument),
        (start, 2, Error::BadAddress),
        ((start & !0xFFFF_FFFF) - 4096, 1, Error::BadAddress),
        (0x10_0000, 1, Error::BadAddress),
        (main as *const () as u64 & !0xFFF, 1, Error::BadAddress),
    ] {
        assert_eq!(release(address, pages), Err(error), "{address:#x} {pages}");
    }
    assert_eq!(release(start, 1), Ok(0));
    assert_eq!(release(start, 1), Err(Error::BadAddress));
    let result = try_call(abi::WRITE, [start, 8, 0, 0]);
    assert_eq!(result, Err(Error::BadAddress));
    // The same address, but not the same memory.
    let third = uno::allocate(1).expect("there is memory");
    assert_eq!(third.as_ptr() as u64, start);
    assert!(third.iter().all(|&byte| byte == 0));
    assert!(first.iter().all(|&byte| byte == 1));
}

fn test_heap() {
    use alloc::{boxed::Box, collections::BTreeMap, string::String, vec::Vec};

    let (_, before) = uno::memory();
    for _ in 0..3 {
        let mut numbers = Vec::new();
        for i in 0..100_000u64 {
            numbers.push(i);
        }
        assert_eq!(numbers.iter().sum::<u64>(), 4_999_950_000);
        let mut names = BTreeMap::new();
        for i in 0..500 {
            names.insert(alloc::format!("name {i}"), Box::new(i));
        }
        for i in (0..500).step_by(2) {
            assert_eq!(names.remove(&alloc::format!("name {i}")), Some(Box::new(i)));
        }
        assert_eq!(names.len(), 250);
        assert_eq!(names.values().map(|value| **value).sum::<i32>(), 62_500);
        let text: String = names.into_keys().collect();
        assert!(text.starts_with("name 1name 101name 103"));
    }
    // Big parts go back to the kernel, and small ones get used again.
    let (_, after) = uno::memory();
    assert!(
        before.saturating_sub(after) < 1 << 20,
        "{before} became {after}"
    );

    #[repr(align(1024))]
    struct Aligned([u8; 100]);
    let aligned = [0; 5].map(|_: i32| Box::new(Aligned([7; 100])));
    for value in &aligned {
        assert!((&raw const **value as usize).is_multiple_of(1024));
        assert_eq!(value.0, [7; 100]);
    }
}

fn test_bad_arguments() {
    let code = main as *const () as u64;
    let data = DATA.as_ptr() as u64;
    let end = uno::allocate(1)
        .expect("there is memory")
        .as_ptr_range()
        .end as u64;
    let unmapped = end + (1 << 30);
    let (kernel, last) = (0x10_0000, u64::MAX - 4);
    let path = "/x".as_ptr() as u64;
    let transfer = |number: u64, address: u64, length: u64| {
        let transfer = abi::Transfer {
            path: [path, 2],
            offset: 0,
            data: [address, length],
        };
        try_call(number, [&raw const transfer as u64, 0, 0, 0])
    };

    for address in [0, kernel, unmapped, 1 << 47, 1 << 63, last] {
        let result = try_call(abi::WRITE, [address, 8, 0, 0]);
        assert_eq!(result, Err(Error::BadAddress), "{address:#x}");
        for arguments in [[address, 1, data, 1], [data, 1, address, 1]] {
            assert!(try_call(abi::START, arguments).is_err(), "{address:#x}");
        }
        for number in [abi::READ_FILE, abi::WRITE_FILE, abi::MAKE_FOLDER, abi::PLAY] {
            let result = try_call(number, [address, 1, 0, 0]);
            assert_eq!(result, Err(Error::BadAddress), "{address:#x}");
        }
        for arguments in [[address, 1, data, 1], [path, 1, address, 1]] {
            let result = try_call(abi::MOVE, arguments);
            assert_eq!(result, Err(Error::BadAddress), "{address:#x}");
        }
        // The path is fine, but the data is not. Nothing may be left of it.
        let result = transfer(abi::REPLACE_FILE, address, 8);
        assert_eq!(result, Err(Error::BadAddress), "{address:#x}");
        assert_eq!(files::describe("/x").err(), Some(Error::NotFound));
    }
    for address in [0, kernel, unmapped, last, code, unmapped - 100] {
        files::write("/x", &[7; 5000]).expect("there is room");
        let result = transfer(abi::READ_FILE, address, 8);
        assert_eq!(result, Err(Error::BadAddress), "{address:#x}");
        for number in [abi::DESCRIBE, abi::LIST] {
            let top = b"/";
            let result = try_call(number, [top.as_ptr() as u64, 1, address, 0]);
            assert_eq!(result, Err(Error::BadAddress), "{address:#x}");
        }
        let result = try_call(abi::GET_FOLDER, [address, 100, 0, 0]);
        assert_eq!(result, Err(Error::BadAddress), "{address:#x}");
    }
    // The start is fine, but the end is not.
    for (number, address, length) in [
        (abi::READ_FILE, end - 4999, 5000),
        (abi::REPLACE_FILE, end - 4999, 5000),
        (abi::REPLACE_FILE, end - 8, u64::MAX),
    ] {
        let result = transfer(number, address, length);
        assert_eq!(result, Err(Error::BadAddress));
    }
    let result = transfer(abi::REPLACE_FILE, end - 8, u64::MAX - end);
    assert_eq!(result, Err(Error::Full));
    for count in [u64::MAX, u64::MAX / 4, 1 << 40] {
        assert!(try_call(abi::PLAY, [end - 4, count, 0, 0]).is_err());
    }
    let info = files::describe("/x").expect("the old contents are there");
    assert_eq!(info.size, 5000);
    files::remove("/x").expect("it is there");
    let result = try_call(abi::GET_FOLDER, [end - 8, 0, 0, 0]);
    assert_eq!(result, Err(Error::BadArgument));
    let result = files::write("/a\nb", b"");
    assert_eq!(result, Err(Error::BadName));

    let bad_text = [0xFFu8; 4];
    let result = try_call(abi::WRITE, [bad_text.as_ptr() as u64, 4, 0, 0]);
    assert_eq!(result, Err(Error::BadArgument));
    let result = try_call(abi::START, [data, 1 << 40, data, 0]);
    assert_eq!(result, Err(Error::BadArgument));
    together::test_bad_arguments();
    for number in [11, 12, 13, 999, 1000, u64::MAX] {
        assert_eq!(try_call(number, [0; 4]), Err(Error::UnknownCall));
    }
}

pub fn start(argument: &str) -> Program {
    Program::start("test", argument).expect("it can start")
}

fn test_programs() {
    assert_eq!(start("exit").wait(), Ok(Ending::Exited(7)));
    assert_eq!(start("argument test").wait(), Ok(Ending::Exited(13)));
    assert_eq!(start("read-kernel").wait(), Ok(Ending::Crashed));
    let result = Program::start("missing", "");
    assert_eq!(result, Err(Error::NotFound));
    // The first tasks belong to the kernel.
    for id in [0, 1, 2, u64::MAX] {
        assert_eq!(try_call(abi::STOP, [id, 0, 0, 0]), Err(Error::NotFound));
        assert_eq!(try_call(abi::WAIT, [id, 0, 0, 0]), Err(Error::NotFound));
    }
}

fn test_files() {
    let mut buffer = [0; MAX_PATH];
    assert_eq!(files::folder(&mut buffer), "/");
    assert_eq!(files::set_folder("/nowhere"), Err(Error::NotFound));
    files::set_folder("tests").expect("the kernel made this");
    assert_eq!(files::folder(&mut buffer), "/tests");

    // It is not a multiple of the size of a block, and does not start at one.
    let data = uno::allocate(5).expect("there is memory");
    let data = &mut data[100..17_000];
    for (i, byte) in data.iter_mut().enumerate() {
        *byte = (i / 3 + i / 1000) as u8;
    }
    files::write("data", data).expect("there is room");
    let copy = uno::allocate(5).expect("there is memory");
    assert_eq!(files::read("/tests/DATA", 0, copy), Ok(data.len()));
    assert!(copy[..data.len()] == *data && copy[data.len()..].iter().all(|&b| b == 0));
    assert_eq!(files::read("data", 5000, &mut copy[..7000]), Ok(7000));
    assert!(copy[..7000] == data[5000..12_000]);
    files::write_at("data", 4000, b"changed").expect("it is there");
    files::append("data", b"more").expect("it is there");
    assert_eq!(files::read("data", 3999, &mut copy[..9]), Ok(9));
    assert_eq!(copy[1..8], *b"changed");
    let end = data.len() as u64;
    assert_eq!(files::read("data", end, copy), Ok(4));
    assert_eq!(copy[..4], *b"more");
    assert_eq!(files::read("data", u64::MAX, copy), Ok(0));

    files::make_folder("folder").expect("there is room");
    files::move_to("data", "folder/moved").expect("it is there");
    let info = files::describe("folder/moved").expect("it is there");
    assert_eq!((info.name(), info.size), ("moved", end + 4));
    assert!(!info.is_folder() && info.changed > 1_767_225_600);
    assert!(files::describe("/").is_ok_and(|top| top.is_folder()));
    let mut list = files::list("folder");
    let first = list.next().and_then(Result::ok);
    assert_eq!(first.map(|first| first.size), Some(end + 4));
    assert!(list.next().is_none());
    assert_eq!(
        files::list("data").next().map(|r| r.err()),
        Some(Some(Error::NotFound))
    );
    assert_eq!(files::remove("folder"), Err(Error::NotEmpty));

    // Other programs start in the same folder.
    assert_eq!(start("check folder").wait(), Ok(Ending::Exited(5)));
    files::remove("folder/moved").expect("it is there");
    files::remove("folder").expect("it is empty");
    let (total, free) = files::space().expect("there is a disk");
    assert!(0 < free && free < total);
    let result = try_call(abi::SPACE, [2, 0, 0, 0]);
    assert_eq!(result, Err(Error::BadArgument));
}

fn test_devices() {
    let volume = sound::volume().expect("there is a sound card");
    assert_eq!(
        sound::set_volume(101).err(),
        None,
        "it gets as loud as it can"
    );
    assert_eq!(sound::volume(), Ok(100));
    sound::set_volume(0).expect("there is a sound card");
    assert_eq!(sound::play(&[[1000, -1000]; 1000]), Ok(()));
    // It takes a moment until someone could hear it.
    assert!(sound::waiting().is_ok_and(|count| count > 0));
    // Threads do not wait for each other.
    let thread = uno::threads::start(sound::waiting).expect("there is room for it");
    assert_eq!(thread.wait(), Ok(0));
    uno::sleep(500);
    assert_eq!(sound::waiting(), Ok(0));
    sound::set_volume(volume).expect("there is a sound card");

    let (width, height) = uno::screen_size();
    assert!(width >= 640 && height >= 480);
    // Nobody moves it in the tests.
    let known = mouse::read_within(Mouse::default(), 0).expect("it starts in the middle");
    assert!(u32::from(known.x) < width && u32::from(known.y) < height);
    assert_eq!(mouse::read_within(known, 20), Err(Error::TimedOut));

    let router = Ipv4Addr::new(10, 0, 2, 2);
    assert_eq!(network::look_up("10.0.2.2"), Ok(router));
    assert_eq!(network::own_address(), Ok(Ipv4Addr::new(10, 0, 2, 15)));
    assert!(network::ping(router, 2000).is_ok_and(|time| time > 0));
    let result = network::ping(Ipv4Addr::UNSPECIFIED, 0);
    assert_eq!(result, Err(Error::BadArgument));
    let result = try_call(abi::PING, [1 << 32, 0, 0, 0]);
    assert_eq!(result, Err(Error::BadArgument));
    test_connections();
    test_messages();
}

/// Talks to itself, once with the address that never leaves a device, and once
/// with the one from the network.
fn test_connections() {
    let own = network::own_address().expect("there is a network");
    let nobody = Connection::new((Ipv4Addr::LOCALHOST, 81), 1000);
    assert_eq!(nobody, Err(Error::Refused));
    let listener = Listener::new(80).expect("the port is free");
    assert_eq!(Listener::new(80), Err(Error::AlreadyInUse));
    assert_eq!(listener.accept(20), Err(Error::TimedOut));

    for address in [Ipv4Addr::LOCALHOST, own] {
        let one = Connection::new((address, 80), 1000).expect("someone listens");
        let two = listener.accept(1000).expect("someone connected");
        assert_eq!(two.other_end().map(|(from, _)| from), Ok(address));
        assert_eq!(one.other_end(), Ok((address, 80)));
        let mut buffer = [0; 3000];
        assert_eq!(two.receive(&mut buffer, 20), Err(Error::TimedOut));

        // More than fits into the memory for one connection.
        const SIZE: usize = 200_000;
        let byte = |place: usize| (place % 251) as u8;
        let (mut sent, mut received) = (0, 0);
        while received < SIZE {
            let count = (SIZE - sent).min(buffer.len());
            let data: [u8; 3000] = core::array::from_fn(|i| byte(sent + i));
            one.send(&data[..count]).expect("there is room");
            sent += count;
            let count = two.receive(&mut buffer, 5000).expect("data comes in");
            for (i, &value) in buffer[..count].iter().enumerate() {
                assert_eq!(value, byte(received + i));
            }
            received += count;
        }
        // One end can be done before the other one.
        two.send(b"thanks").expect("it is open");
        drop(two);
        assert_eq!(one.receive(&mut buffer, 1000), Ok(6));
        assert_eq!(&buffer[..6], b"thanks");
        assert_eq!(one.receive(&mut buffer, 1000), Ok(0));
    }
    // There are more of these than places for connections.
    for _ in 0..300 {
        let one = Connection::new((own, 80), 1000).expect("someone listens");
        drop(listener.accept(1000).expect("someone connected"));
        assert_eq!(one.receive(&mut [0; 1], 1000), Ok(0));
    }

    for call in [abi::SEND, abi::RECEIVE, abi::CLOSE, abi::ACCEPT] {
        let result = try_call(call, [999_999, 0, 0, 0]);
        assert_eq!(result, Err(Error::BadArgument));
    }
}

fn test_messages() {
    let one = Port::new(0).expect("one is free");
    let two = Port::new(5000).expect("it is free");
    assert_eq!(Port::new(5000), Err(Error::AlreadyInUse));
    let mut buffer = [0; 5];
    let to = (Ipv4Addr::LOCALHOST, two.number());
    one.send(to, b"hi").expect("it fits");
    one.send(to, b"too long").expect("it fits");
    let from = (Ipv4Addr::LOCALHOST, one.number());
    assert_eq!(two.receive(&mut buffer, 1000), Ok((2, from)));
    assert_eq!(&buffer[..2], b"hi");
    assert_eq!(two.receive(&mut buffer, 1000), Ok((5, from)));
    assert_eq!(&buffer, b"too l");
    assert_eq!(two.receive(&mut buffer, 20), Err(Error::TimedOut));
    let result = one.send(to, &[0; abi::MAX_MESSAGE + 1]);
    assert_eq!(result, Err(Error::BadArgument));
}

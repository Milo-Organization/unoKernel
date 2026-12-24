//! Used by the kernel's self tests. Without an argument it tries every system
//! call. With one, it does something that has to end in a certain way.

#![no_std]
#![no_main]

use core::arch::asm;
use core::hint::black_box;
use core::sync::atomic::AtomicU64;
use uno::files::{self, MAX_PATH};
use uno::mouse::{self, Mouse};
use uno::network::{self, Ipv4Addr};
use uno::{Ending, Error, PAGE_SIZE, Program, abi, call, sound};

uno::program!(main);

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
fn overflow(depth: u64) -> u64 {
    let filler = black_box([depth; 64]);
    overflow(depth + 1) + filler[0]
}

/// Passes numbers that make no sense for the call.
fn try_call(number: u64, arguments: [u64; 4]) -> Result<u64, Error> {
    // SAFETY: the kernel has to refuse these.
    unsafe { call(number, arguments) }
}

fn test_everything() {
    assert_eq!(black_box(&TEXTS).join(), "these need relocations".len());
    test_registers();
    test_memory();
    test_bad_arguments();
    test_programs();
    test_files();
    test_devices();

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
    for number in [11, 12, 13, 32, 1000, u64::MAX] {
        assert_eq!(try_call(number, [0; 4]), Err(Error::UnknownCall));
    }
}

fn start(argument: &str) -> Program {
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
}

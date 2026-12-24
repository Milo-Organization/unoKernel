//! Used by the kernel's self tests. Without an argument it tries every system
//! call. With one, it does something that has to end in a certain way.

#![no_std]
#![no_main]

use core::arch::asm;
use core::hint::black_box;
use core::sync::atomic::AtomicU64;
use uno::{BLOCK_SIZE, Ending, Error, PAGE_SIZE, Program, abi, call, storage};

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
    test_storage();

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

    for address in [0, kernel, unmapped, 1 << 47, 1 << 63, last] {
        let result = try_call(abi::WRITE, [address, 8, 0, 0]);
        assert_eq!(result, Err(Error::BadAddress), "{address:#x}");
        for arguments in [[address, 1, data, 1], [data, 1, address, 1]] {
            assert!(try_call(abi::START, arguments).is_err(), "{address:#x}");
        }
        let result = try_call(abi::STORAGE_WRITE, [0, address, 0, 0]);
        assert_eq!(result, Err(Error::BadAddress), "{address:#x}");
    }
    for address in [0, kernel, unmapped, last, code, unmapped - 100] {
        let result = try_call(abi::STORAGE_READ, [0, address, 0, 0]);
        assert_eq!(result, Err(Error::BadAddress), "{address:#x}");
    }
    // The start is fine, but the end is not.
    let result = try_call(abi::STORAGE_WRITE, [0, end - 8, 0, 0]);
    assert_eq!(result, Err(Error::BadAddress));

    let bad_text = [0xFFu8; 4];
    let result = try_call(abi::WRITE, [bad_text.as_ptr() as u64, 4, 0, 0]);
    assert_eq!(result, Err(Error::BadArgument));
    let result = try_call(abi::START, [data, 1 << 40, data, 0]);
    assert_eq!(result, Err(Error::BadArgument));
    for number in [14, 1000, u64::MAX] {
        assert_eq!(try_call(number, [0; 4]), Err(Error::UnknownCall));
    }
}

fn test_programs() {
    let start = |argument| Program::start("test", argument).expect("it can start");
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

fn test_storage() {
    let size = storage::size().expect("there is a disk for tests");
    let mut buffer = [0; BLOCK_SIZE];
    let pattern: [u8; BLOCK_SIZE] = core::array::from_fn(|i| (i / 3) as u8);
    storage::write(size - 1, &pattern).expect("the block exists");
    storage::read(size - 1, &mut buffer).expect("the block exists");
    assert!(buffer == pattern);
    storage::write(size - 1, &[0; BLOCK_SIZE]).expect("the block exists");
    for block in [size, u64::MAX] {
        let result = storage::read(block, &mut buffer);
        assert_eq!(result, Err(Error::BadArgument));
        assert_eq!(storage::write(block, &buffer), Err(Error::BadArgument));
    }
}

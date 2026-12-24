//! CPU exceptions: what the processor raises when code does something wrong.
//! Hardware interrupts come in the same way, and are passed on from here.

use super::segments::{self, CRITICAL_STACK, KERNEL_CODE, TablePointer};
use super::{context, interrupts, processors};
use crate::abi::Ending;
use crate::console::log;
use crate::memory::frames::FRAME_SIZE;
use crate::process::{program, syscall, task};
use crate::util::sync::BootCell;
use crate::{print, println};
use core::arch::{asm, naked_asm};
use core::mem::size_of;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const NON_MASKABLE: usize = 2;
const BREAKPOINT: usize = 3;
const DOUBLE_FAULT: usize = 8;
const PAGE_FAULT: usize = 14;
const MACHINE_CHECK: usize = 18;

const NAMES: [&str; 32] = [
    "divide error",
    "debug",
    "non-maskable interrupt",
    "breakpoint",
    "overflow",
    "bound range exceeded",
    "invalid opcode",
    "device not available",
    "double fault",
    "reserved (9)",
    "invalid task state",
    "segment not present",
    "stack segment fault",
    "general protection fault",
    "page fault",
    "reserved (15)",
    "x87 floating point",
    "alignment check",
    "machine check",
    "SIMD floating point",
    "virtualization",
    "control protection",
    "reserved (22)",
    "reserved (23)",
    "reserved (24)",
    "reserved (25)",
    "reserved (26)",
    "reserved (27)",
    "hypervisor injection",
    "VMM communication",
    "security",
    "reserved (31)",
];

#[repr(C)]
#[derive(Clone, Copy)]
struct Gate {
    offset_low: u16,
    segment: u16,
    stack: u8,
    flags: u8,
    offset_middle: u16,
    offset_high: u32,
    reserved: u32,
}

const EMPTY: Gate = Gate {
    offset_low: 0,
    segment: 0,
    stack: 0,
    flags: 0,
    offset_middle: 0,
    offset_high: 0,
    reserved: 0,
};

static TABLE: BootCell<[Gate; 256]> = BootCell::new([EMPTY; 256]);
static BREAKPOINTS: AtomicUsize = AtomicUsize::new(0);

pub fn breakpoints_seen() -> usize {
    BREAKPOINTS.load(Ordering::Relaxed)
}

/// The state of the interrupted code, in the order `common_entry` pushes it.
#[repr(C)]
#[derive(Default)]
pub struct Frame {
    r15: u64,
    r14: u64,
    r13: u64,
    r12: u64,
    r11: u64,
    r10: u64,
    r9: u64,
    r8: u64,
    rbp: u64,
    rdi: u64,
    rsi: u64,
    rdx: u64,
    rcx: u64,
    rbx: u64,
    rax: u64,
    vector: u64,
    error: u64,
    rip: u64,
    cs: u64,
    rflags: u64,
    rsp: u64,
    ss: u64,
}

impl Frame {
    /// What a program starts with. See `abi.rs` for the registers.
    pub fn for_program(entry: u64, stack: u64, argument: (u64, u64)) -> Self {
        Self {
            rdi: argument.0,
            rsi: argument.1,
            rip: entry,
            cs: segments::PROGRAM_CODE.into(),
            rflags: 0x202, // interrupts on
            rsp: stack,
            ss: segments::PROGRAM_DATA.into(),
            ..Self::default()
        }
    }

    /// The number and the arguments of a system call.
    pub fn system_call(&self) -> (u64, [u64; 4]) {
        (self.rax, [self.rdi, self.rsi, self.rdx, self.r10])
    }

    pub fn set_result(&mut self, result: u64) {
        self.rax = result;
    }

    /// Was a program running, and not the kernel?
    fn is_from_program(&self) -> bool {
        self.cs & 3 == 3
    }
}

/// Saves the registers, calls `handle`, and resumes the interrupted code.
///
/// The CPU aligns the stack to 16 bytes and pushes 5 values. With the error
/// code, the vector and 15 registers that makes 22, so `call` is aligned too.
#[unsafe(naked)]
pub unsafe extern "sysv64" fn common_entry() {
    naked_asm!(
        "push rax",
        "push rbx",
        "push rcx",
        "push rdx",
        "push rsi",
        "push rdi",
        "push rbp",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "cld",
        "mov rdi, rsp",
        "call {handle}",
        "jmp {resume}",
        handle = sym handle,
        resume = sym resume,
    )
}

/// Where a new program starts, after `context::switch`.
#[unsafe(naked)]
pub unsafe extern "sysv64" fn begin_program() {
    extern "sysv64" fn leave() {
        processors::leave_kernel();
    }
    naked_asm!(
        // The `Frame` has 22 values, so the stack is aligned here.
        "call {leave}",
        "jmp {resume}",
        leave = sym leave,
        resume = sym resume,
    )
}

/// Goes back to the code that the `Frame` on the stack describes.
#[unsafe(naked)]
pub unsafe extern "sysv64" fn resume() {
    naked_asm!(
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rbp",
        "pop rdi",
        "pop rsi",
        "pop rdx",
        "pop rcx",
        "pop rbx",
        "pop rax",
        "add rsp, 16", // drop the vector and the error code
        "iretq",
    )
}

/// Does the CPU push an error code for this exception?
const fn has_error_code(vector: usize) -> bool {
    matches!(vector, 8 | 10..=14 | 17 | 21 | 29 | 30)
}

/// One entry point per exception, because the CPU does not say which it was.
#[unsafe(naked)]
unsafe extern "sysv64" fn entry<const VECTOR: usize>() {
    naked_asm!(
        ".if {has_error} == 0",
        "push 0",
        ".endif",
        "push {vector}",
        "jmp {common}",
        has_error = const has_error_code(VECTOR) as usize,
        vector = const VECTOR,
        common = sym common_entry,
    )
}

macro_rules! entries {
    ($($vector:literal)*) => { [$(entry::<$vector> as unsafe extern "sysv64" fn()),*] };
}

static ENTRIES: [unsafe extern "sysv64" fn(); 32] = entries!(
    0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31
);

/// Set while a test tries something that may fault.
static PROBING: AtomicBool = AtomicBool::new(false);

fn probe(attempt: unsafe extern "sysv64" fn(u64) -> u64, address: u64) -> bool {
    PROBING.store(true, Ordering::Relaxed);
    // SAFETY: a fault ends the attempt with 0. Otherwise it changes nothing.
    let result = unsafe { attempt(address) };
    PROBING.store(false, Ordering::Relaxed);
    result == 1
}

/// Tests whether the CPU allows reading a byte.
pub fn can_read(address: u64) -> bool {
    #[unsafe(naked)]
    unsafe extern "sysv64" fn attempt(_address: u64) -> u64 {
        naked_asm!("mov al, [rdi]", "mov eax, 1", "ret")
    }
    probe(attempt, address)
}

/// Tests whether the CPU allows writing a byte, without changing it.
pub fn can_write(address: u64) -> bool {
    #[unsafe(naked)]
    unsafe extern "sysv64" fn attempt(_address: u64) -> u64 {
        naked_asm!("lock or byte ptr [rdi], 0", "mov eax, 1", "ret")
    }
    probe(attempt, address)
}

/// Tests whether the CPU allows running code. There must be a return
/// instruction at the address.
pub fn can_execute(address: u64) -> bool {
    #[unsafe(naked)]
    unsafe extern "sysv64" fn attempt(_address: u64) -> u64 {
        naked_asm!("mov eax, 1", "jmp rdi")
    }
    probe(attempt, address)
}

/// Where a failed attempt continues. The attempts leave the stack alone, so
/// this returns to `probe`.
#[unsafe(naked)]
unsafe extern "sysv64" fn attempt_failed() {
    naked_asm!("xor eax, eax", "ret")
}

fn page_fault_address() -> u64 {
    let address: u64;
    // SAFETY: reading CR2 has no side effects.
    unsafe { asm!("mov {}, cr2", out(reg) address, options(nomem, nostack)) };
    address
}

/// These use a stack of their own, and mean that something is badly wrong with
/// the kernel or the device, whatever was running.
fn is_critical(vector: usize) -> bool {
    matches!(vector, NON_MASKABLE | DOUBLE_FAULT | MACHINE_CHECK)
}

/// Says what a program did wrong. The kernel goes on without it.
fn describe_crash(frame: &Frame, vector: usize, address: u64) {
    println!(
        "{} crashed at {:#x}: {}",
        task::current_name(),
        frame.rip,
        NAMES[vector]
    );
    if vector == PAGE_FAULT {
        describe_page_fault(frame, address);
    }
}

fn describe_page_fault(frame: &Frame, address: u64) {
    let attempt = match frame.error {
        e if e & 1 << 4 != 0 => "running code",
        e if e & 1 << 1 != 0 => "writing",
        _ => "reading",
    };
    let reason = if frame.error & 1 != 0 {
        "not allowed"
    } else {
        "nothing is mapped there"
    };
    println!("{attempt} at {address:#x}: {reason}");
}

extern "sysv64" fn handle(frame: &mut Frame) {
    let vector = frame.vector as usize;
    if frame.is_from_program() && !is_critical(vector) {
        // The next page fault on this processor changes this.
        let address = page_fault_address();
        let is_interrupt = vector >= ENTRIES.len() && vector != context::SYSTEM_CALL;
        if is_interrupt {
            interrupts::handle(vector);
        }
        // SAFETY: the program was running with interrupts on.
        unsafe { interrupts::enable() };
        processors::enter_kernel();
        match vector {
            context::SYSTEM_CALL => syscall::handle(frame),
            _ if is_interrupt => task::give_way(),
            PAGE_FAULT if program::add_stack(address, 1) => {}
            _ => {
                describe_crash(frame, vector, address);
                task::finish(Ending::Crashed);
            }
        }
        if task::is_stopping() {
            task::finish(Ending::Stopped);
        }
        processors::leave_kernel();
        return;
    }
    if vector == NON_MASKABLE && log::is_other_panicking() {
        super::halt();
    }
    if vector >= ENTRIES.len() {
        interrupts::handle(vector);
        return;
    }
    if vector == BREAKPOINT {
        BREAKPOINTS.fetch_add(1, Ordering::Relaxed);
        return;
    }
    if vector == PAGE_FAULT && PROBING.swap(false, Ordering::Relaxed) {
        frame.rip = attempt_failed as *const () as u64;
        return;
    }
    log::start_panic();
    println!("\nCPU exception {vector}: {}", NAMES[vector]);
    let address = page_fault_address();
    if vector == PAGE_FAULT {
        describe_page_fault(frame, address);
    }
    // Reporting the page fault needs the stack too, so running out of stack
    // ends up as a double fault.
    if vector == PAGE_FAULT || vector == DOUBLE_FAULT {
        for (name, guard) in super::guard_pages() {
            if address / FRAME_SIZE * FRAME_SIZE == guard {
                println!("the {name} is full");
            }
        }
    }
    // Two per line, so that everything fits on a small screen.
    let registers = [
        ("rip", frame.rip),
        ("err", frame.error),
        ("cs ", frame.cs),
        ("flg", frame.rflags),
        ("ss ", frame.ss),
        ("rsp", frame.rsp),
        ("rbp", frame.rbp),
        ("rax", frame.rax),
        ("rbx", frame.rbx),
        ("rcx", frame.rcx),
        ("rdx", frame.rdx),
        ("rsi", frame.rsi),
        ("rdi", frame.rdi),
        ("r8 ", frame.r8),
        ("r9 ", frame.r9),
        ("r10", frame.r10),
        ("r11", frame.r11),
        ("r12", frame.r12),
        ("r13", frame.r13),
        ("r14", frame.r14),
        ("r15", frame.r15),
    ];
    for pair in registers.chunks(2) {
        for (name, value) in pair {
            print!("{name} {value:016x}  ");
        }
        println!();
    }
    panic!("unhandled CPU exception");
}

/// Fills in the exception table.
///
/// # Safety
/// Must be called once, before `load`, with interrupts off.
pub unsafe fn prepare() {
    // SAFETY: the caller promises nothing else is using the table.
    let table = unsafe { TABLE.get_mut() };
    let entries = |vector| match vector {
        0..32 => ENTRIES[vector],
        interrupts::TIMER => entry::<{ interrupts::TIMER }>,
        interrupts::KEYBOARD => entry::<{ interrupts::KEYBOARD }>,
        interrupts::MOUSE => entry::<{ interrupts::MOUSE }>,
        interrupts::WAKE => entry::<{ interrupts::WAKE }>,
        interrupts::FORGET => entry::<{ interrupts::FORGET }>,
        interrupts::SPURIOUS => entry::<{ interrupts::SPURIOUS }>,
        _ => entry::<{ interrupts::UNEXPECTED }>,
    };
    for (vector, gate) in table.iter_mut().enumerate() {
        let address = entries(vector) as usize as u64;
        *gate = Gate {
            offset_low: address as u16,
            segment: KERNEL_CODE,
            stack: if is_critical(vector) {
                CRITICAL_STACK
            } else {
                0
            },
            flags: 0x8E, // present, interrupt gate
            offset_middle: (address >> 16) as u16,
            offset_high: (address >> 32) as u32,
            reserved: 0,
        };
    }
}

/// Makes the CPU use the exception table.
///
/// # Safety
/// Must be called after `prepare` and `segments::init`.
pub unsafe fn load() {
    let pointer = TablePointer {
        limit: size_of::<[Gate; 256]>() as u16 - 1,
        base: TABLE.as_ptr() as u64,
    };
    // SAFETY: the table is filled in and lives forever.
    unsafe { asm!("lidt [{}]", in(reg) &pointer, options(readonly, nostack, preserves_flags)) };
}

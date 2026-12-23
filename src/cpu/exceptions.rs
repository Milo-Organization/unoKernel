//! CPU exceptions: what the processor raises when code does something wrong.

use super::segments::{CRITICAL_STACK, KERNEL_CODE, TablePointer};
use crate::sync::BootCell;
use crate::{print, println};
use core::arch::{asm, naked_asm};
use core::mem::size_of;
use core::sync::atomic::{AtomicUsize, Ordering};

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

/// The interrupted program's state, in the order `common_entry` pushes it.
#[repr(C)]
struct Frame {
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

/// Saves the registers, calls `handle`, and resumes the interrupted code.
///
/// The CPU aligns the stack to 16 bytes and pushes 5 values. With the error
/// code, the vector and 15 registers that makes 22, so `call` is aligned too.
#[unsafe(naked)]
unsafe extern "sysv64" fn common_entry() {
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
        handle = sym handle,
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

extern "sysv64" fn handle(frame: &Frame) {
    let vector = frame.vector as usize;
    if vector == BREAKPOINT {
        BREAKPOINTS.fetch_add(1, Ordering::Relaxed);
        return;
    }
    crate::log::start_panic();
    println!("\nCPU exception {vector}: {}", NAMES[vector]);
    if vector == PAGE_FAULT {
        let address: u64;
        // SAFETY: reading CR2 has no side effects.
        unsafe { asm!("mov {}, cr2", out(reg) address, options(nomem, nostack)) };
        println!("address: {address:#x}");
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
    for (vector, entry) in ENTRIES.iter().enumerate() {
        let address = *entry as usize as u64;
        let critical = matches!(vector, NON_MASKABLE | DOUBLE_FAULT | MACHINE_CHECK);
        table[vector] = Gate {
            offset_low: address as u16,
            segment: KERNEL_CODE,
            stack: if critical { CRITICAL_STACK } else { 0 },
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

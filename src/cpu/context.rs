//! Moving the CPU from one task to another, and into and out of programs.

use super::exceptions::{self, Frame};
use super::processors::Processor;
use super::{registers, segments};
use core::arch::x86_64::{__cpuid, __cpuid_count};
use core::arch::{asm, naked_asm};
use core::sync::atomic::{AtomicBool, Ordering};

/// The number in a `Frame` that stands for a system call.
pub const SYSTEM_CALL: usize = 0x101;

const EXTENDED_FEATURES: u32 = 0xC000_0080;
const ENABLE_SYSTEM_CALLS: u64 = 1 << 0;
const CALL_SEGMENTS: u32 = 0xC000_0081;
const CALL_ENTRY: u32 = 0xC000_0082;
const CALL_CLEARED_FLAGS: u32 = 0xC000_0084;

/// The base of the FS segment.
const THREAD_POINTER: u32 = 0xC000_0100;
/// What the `swapgs` instruction puts in the base of the GS segment.
const HIDDEN_BASE: u32 = 0xC000_0102;

/// Prepares this processor for running programs.
///
/// # Safety
/// Must be called once on each processor, after `segments::init` and `paging::init`.
pub unsafe fn init(processor: &'static Processor) {
    let features = __cpuid_count(7, 0);
    let (mut cr0, mut cr4): (u64, u64);
    // SAFETY: reading these has no side effects.
    unsafe {
        asm!("mov {}, cr0", "mov {}, cr4", out(reg) cr0, out(reg) cr4,
            options(nomem, nostack, preserves_flags));
    }
    // Programs may use the vector registers that every 64-bit CPU has, and those
    // of AVX. `VectorRegisters` keeps them apart. Even bigger ones stay off.
    let has_avx = can_save_avx();
    cr0 = cr0 & !(1 << 2 | 1 << 3) | 1 << 1 | 1 << 5;
    cr4 = cr4 | 1 << 9 | 1 << 10;
    // No performance counters, thread pointers or bigger registers.
    cr4 &= !(1 << 8 | 1 << 16 | 1 << 18);
    cr4 |= u64::from(has_avx) << 18;
    // Hide the addresses of the kernel's tables, and keep the kernel from
    // running or using a program's memory by mistake, if the CPU can.
    cr4 |= u64::from(features.ecx >> 2 & 1) << 11;
    cr4 |= u64::from(features.ebx >> 7 & 1) << 20;
    cr4 |= u64::from(features.ebx >> 20 & 1) << 21;
    // SAFETY: the kernel uses none of what this turns off. These registers exist
    // on every 64-bit CPU, and the entry is ready.
    unsafe {
        asm!("mov cr0, {}", "mov cr4, {}", in(reg) cr0, in(reg) cr4,
            options(nostack, preserves_flags));
        if has_avx {
            asm!("xsetbv", in("ecx") 0, in("eax") SAVED_PARTS, in("edx") 0,
                options(nostack, preserves_flags));
            HAS_AVX.store(true, Ordering::Relaxed);
        }
        registers::write(CALL_SEGMENTS, u64::from(segments::KERNEL_CODE) << 32);
        registers::write(CALL_ENTRY, system_call_entry as *const () as u64);
        registers::write(HIDDEN_BASE, &raw const *processor as u64);
        // Interrupts, single steps, backwards copying and a few more.
        registers::write(CALL_CLEARED_FLAGS, 0x4_7700);
        let features = registers::read(EXTENDED_FEATURES);
        registers::write(EXTENDED_FEATURES, features | ENABLE_SYSTEM_CALLS);
    }
}

/// Builds the same `Frame` as an interrupt, and then goes the same way.
///
/// The CPU does not switch stacks for system calls, so this has to, before it
/// has any free registers. For that, the GS segment leads to the `Processor` for
/// a moment. Interrupts are off here, and nothing else in the kernel uses it.
#[unsafe(naked)]
unsafe extern "sysv64" fn system_call_entry() {
    naked_asm!(
        "swapgs",
        "mov gs:[8], rsp",
        "mov rsp, gs:[0]",
        "push {data}",
        "push qword ptr gs:[8]",
        "swapgs",
        "push r11", // the CPU puts the flags here
        "push {code}",
        "push rcx", // and the address to return to here
        "push 0",
        "push {vector}",
        "jmp {common}",
        data = const segments::PROGRAM_DATA,
        code = const segments::PROGRAM_CODE,
        vector = const SYSTEM_CALL,
        common = sym exceptions::common_entry,
    )
}

/// Chooses the start of the FS segment for the program that runs next. The kernel
/// does not use that segment.
pub fn set_thread_pointer(address: u64) {
    // SAFETY: the callers only pass on addresses that a program could have, so
    // the CPU accepts them.
    unsafe { registers::write(THREAD_POINTER, address) };
}

/// Can `VectorRegisters` keep the registers of AVX, too?
static HAS_AVX: AtomicBool = AtomicBool::new(false);
/// Floating point, vectors of 128 bits, and the other half of those with 256.
const SAVED_PARTS: u32 = 0b111;
/// How much memory that takes, on all CPUs.
const SAVED_SIZE: usize = 512 + 64 + 256;

fn can_save_avx() -> bool {
    const SAVES_ALL_REGISTERS: u32 = 1 << 26;
    const AVX: u32 = 1 << 28;
    let wanted = SAVES_ALL_REGISTERS | AVX;
    let layout = __cpuid_count(13, 2);
    __cpuid(1).ecx & wanted == wanted && (layout.eax, layout.ebx) == (256, 512 + 64)
}

/// The floating point and vector registers. The kernel does not use them, so
/// they only have to change when another program runs.
#[repr(C, align(64))]
pub struct VectorRegisters([u8; SAVED_SIZE]);

impl VectorRegisters {
    /// What a program starts with: zeros, and no exceptions for math errors.
    pub const fn new() -> Self {
        let mut bytes = [0; SAVED_SIZE];
        (bytes[0], bytes[1]) = (0x7F, 0x03);
        (bytes[24], bytes[25]) = (0x80, 0x1F);
        Self(bytes)
    }

    pub fn save(&mut self) {
        // SAFETY: this is the size and alignment that the instructions need.
        unsafe {
            if HAS_AVX.load(Ordering::Relaxed) {
                asm!("xsave64 [{}]", in(reg) self, in("eax") SAVED_PARTS, in("edx") 0,
                    options(nostack, preserves_flags));
            } else {
                asm!("fxsave64 [{}]", in(reg) self, options(nostack, preserves_flags));
            }
        }
    }

    pub fn load(&self) {
        // SAFETY: the contents come from `new` or `save`.
        unsafe {
            if HAS_AVX.load(Ordering::Relaxed) {
                asm!("xrstor64 [{}]", in(reg) self, in("eax") SAVED_PARTS, in("edx") 0,
                    options(nostack, preserves_flags));
            } else {
                asm!("fxrstor64 [{}]", in(reg) self, options(nostack, preserves_flags));
            }
        }
    }
}

/// Picks the stack for interrupts and system calls that programs cause.
///
/// # Safety
/// `top` must be the end of the running task's own stack.
pub unsafe fn use_kernel_stack(top: u64) {
    super::processors::this()
        .kernel_stack
        .store(top, Ordering::Relaxed);
    // SAFETY: the caller promises that this is right.
    unsafe { segments::use_kernel_stack(top) };
}

/// Continues another task. Returns when something continues this one.
///
/// # Safety
/// Interrupts must be off. `load` must be a stack that this function or one of
/// the `prepare` functions left behind, and `root` must be an address space
/// that has the kernel in it. `save` must stay valid until this returns.
#[unsafe(naked)]
pub unsafe extern "sysv64" fn switch(save: *mut u64, load: u64, root: u64) {
    naked_asm!(
        "push rbp",
        "push rbx",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "mov [rdi], rsp",
        "mov cr3, rdx",
        "mov rsp, rsi",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbx",
        "pop rbp",
        "ret",
    )
}

/// How `switch` leaves a stack.
#[repr(C)]
struct Switched {
    r15_to_r12: [u64; 4],
    rbx: u64,
    rbp: u64,
    return_to: u64,
}

/// Makes an unused stack ready for `switch`, which will then call `entry`.
///
/// # Safety
/// `top` must be the end of a stack that nothing uses.
pub unsafe fn prepare_kernel_task(top: u64, entry: extern "sysv64" fn() -> !) -> u64 {
    #[unsafe(naked)]
    unsafe extern "sysv64" fn begin() {
        naked_asm!("sti", "call rbx", "ud2")
    }
    let start = top - size_of::<Switched>() as u64;
    // SAFETY: the caller promises that the stack is free.
    unsafe {
        (start as *mut Switched).write(Switched {
            r15_to_r12: [0; 4],
            rbx: entry as usize as u64,
            rbp: 0,
            return_to: begin as *const () as u64,
        });
    }
    start
}

/// The same for a program. `argument` is the address and length to give to it.
///
/// # Safety
/// `top` must be the end of a stack that nothing uses.
pub unsafe fn prepare_program(top: u64, entry: u64, stack: u64, argument: (u64, u64)) -> u64 {
    let frame = top - size_of::<Frame>() as u64;
    let start = frame - size_of::<Switched>() as u64;
    // SAFETY: the caller promises that the stack is free.
    unsafe {
        (frame as *mut Frame).write(Frame::for_program(entry, stack, argument));
        (start as *mut Switched).write(Switched {
            r15_to_r12: [0; 4],
            rbx: 0,
            rbp: 0,
            return_to: exceptions::begin_program as *const () as u64,
        });
    }
    start
}

/// Runs something with interrupts on, and then leaves them as they were.
pub fn with_interrupts<R>(action: impl FnOnce() -> R) -> R {
    let flags: u64;
    // SAFETY: this is only for the time after `interrupts::init`, and the flags
    // go back to what they were.
    unsafe {
        asm!("pushfq", "pop {}", "sti", out(reg) flags);
        let result = action();
        asm!("push {}", "popfq", in(reg) flags);
        result
    }
}

/// Runs something with interrupts off, and then leaves them as they were.
pub fn without_interrupts<R>(action: impl FnOnce() -> R) -> R {
    let flags: u64;
    // SAFETY: turning interrupts off is always allowed, and the flags go back to
    // what they were.
    unsafe {
        asm!("pushfq", "pop {}", "cli", out(reg) flags);
        let result = action();
        asm!("push {}", "popfq", in(reg) flags);
        result
    }
}

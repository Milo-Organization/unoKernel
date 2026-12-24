//! Segments and the task state segment. 64-bit code barely uses segmentation,
//! but the CPU still needs a code segment and a separate stack for the faults
//! that happen when the normal stack is broken.

use super::Stack;
use super::processors::{self, MAX_PROCESSORS};
use crate::util::sync::BootCell;
use core::arch::asm;
use core::mem::size_of;
use core::sync::atomic::{AtomicU64, Ordering};

pub const KERNEL_CODE: u16 = 0x08;
const KERNEL_DATA: u16 = 0x10;
/// For programs. The lowest two bits say how little they are trusted.
pub const PROGRAM_DATA: u16 = 0x18 | 3;
pub const PROGRAM_CODE: u16 = 0x20 | 3;
/// The first of them. Each processor has its own, which takes two entries.
const TASK_STATE: u16 = 0x28;

/// Which entry of the interrupt stack table critical faults use (1 to 7).
pub const CRITICAL_STACK: u8 = 1;

type CriticalStack = Stack<{ 32 * 1024 }>;

static CRITICAL_STACKS: BootCell<[CriticalStack; MAX_PROCESSORS]> =
    BootCell::new([const { CriticalStack::new() }; MAX_PROCESSORS]);

pub fn critical_guard_pages() -> impl Iterator<Item = u64> {
    let first = CRITICAL_STACKS.as_ptr() as u64;
    (0..MAX_PROCESSORS as u64).map(move |i| first + i * size_of::<CriticalStack>() as u64)
}

#[repr(C, packed(4))]
struct TaskState {
    reserved0: u32,
    privilege_stacks: [u64; 3],
    reserved1: u64,
    interrupt_stacks: [u64; 7],
    reserved2: u64,
    reserved3: u16,
    io_map_base: u16,
}

const _: () = assert!(size_of::<TaskState>() == 104);

static TASK_STATES: [BootCell<TaskState>; MAX_PROCESSORS] = [const {
    BootCell::new(TaskState {
        reserved0: 0,
        privilege_stacks: [0; 3],
        reserved1: 0,
        interrupt_stacks: [0; 7],
        reserved2: 0,
        reserved3: 0,
        io_map_base: size_of::<TaskState>() as u16,
    })
}; MAX_PROCESSORS];

/// Null, code and data for the kernel.
pub const KERNEL_SEGMENTS: [u64; 3] = [0, 0x00AF_9B00_0000_FFFF, 0x00CF_9300_0000_FFFF];
/// Data and code for programs.
const PROGRAM_SEGMENTS: [u64; 2] = [0x00CF_F300_0000_FFFF, 0x00AF_FB00_0000_FFFF];

/// All of the above, and then the task states.
type Table = [AtomicU64; TASK_STATE as usize / 8 + 2 * MAX_PROCESSORS];

static TABLE: Table = {
    let mut table = [const { AtomicU64::new(0) }; size_of::<Table>() / 8];
    table[1] = AtomicU64::new(KERNEL_SEGMENTS[1]);
    table[2] = AtomicU64::new(KERNEL_SEGMENTS[2]);
    table[3] = AtomicU64::new(PROGRAM_SEGMENTS[0]);
    table[4] = AtomicU64::new(PROGRAM_SEGMENTS[1]);
    table
};

/// The number of the processor that runs this.
pub fn processor_index() -> usize {
    let index = processors::read_task_register().wrapping_sub(TASK_STATE) / 16;
    // Before `init`, only the first processor runs, with some other value.
    match usize::from(index) {
        index if index < MAX_PROCESSORS => index,
        _ => 0,
    }
}

/// Picks the stack for interrupts that arrive while a program runs.
///
/// # Safety
/// Interrupts must be off, and `top` must be the end of the running task's own
/// stack.
pub unsafe fn use_kernel_stack(top: u64) {
    // SAFETY: with interrupts off, nobody else uses the one of this processor.
    unsafe { TASK_STATES[processor_index()].get_mut().privilege_stacks[0] = top };
}

/// The operand of the `lgdt` and `lidt` instructions.
#[repr(C, packed)]
pub struct TablePointer {
    pub limit: u16,
    pub base: u64,
}

/// # Safety
/// Must be called once on each processor, with its own number and with
/// interrupts off.
pub unsafe fn init(processor: usize) {
    // SAFETY: the caller promises nothing else is using these parts.
    unsafe {
        let offset = (processor + 1) * size_of::<CriticalStack>();
        let stack = CRITICAL_STACKS.as_ptr() as u64 + offset as u64;
        let state = &TASK_STATES[processor];
        state.get_mut().interrupt_stacks[CRITICAL_STACK as usize - 1] = stack;

        let base = state.as_ptr() as u64;
        let limit = size_of::<TaskState>() as u64 - 1;
        let selector = usize::from(TASK_STATE) + processor * 16;
        let descriptor = limit
            | (base & 0x00FF_FFFF) << 16
            | 0x89 << 40 // present, available 64-bit task state
            | (base >> 24 & 0xFF) << 56;
        TABLE[selector / 8].store(descriptor, Ordering::Relaxed);
        TABLE[selector / 8 + 1].store(base >> 32, Ordering::Relaxed);

        let pointer = TablePointer {
            limit: size_of::<Table>() as u16 - 1,
            base: TABLE.as_ptr() as u64,
        };
        asm!(
            "lgdt [{pointer}]",
            // A far return is the way to load a new code segment.
            "push {code}",
            "lea {scratch}, [rip + 2f]",
            "push {scratch}",
            "retfq",
            "2:",
            "mov ds, {data:x}",
            "mov es, {data:x}",
            "mov ss, {data:x}",
            "mov fs, {data:x}",
            "mov gs, {data:x}",
            "ltr {task:x}",
            pointer = in(reg) &pointer,
            code = in(reg) KERNEL_CODE as u64,
            data = in(reg) KERNEL_DATA as u32,
            task = in(reg) selector as u32,
            scratch = out(reg) _,
        );
    }
}

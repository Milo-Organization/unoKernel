//! Segments and the task state segment. 64-bit code barely uses segmentation,
//! but the CPU still needs a code segment and a separate stack for the faults
//! that happen when the normal stack is broken.

use super::{Stack, top_of};
use crate::util::sync::BootCell;
use core::arch::asm;
use core::mem::size_of;

pub const KERNEL_CODE: u16 = 0x08;
const KERNEL_DATA: u16 = 0x10;
/// For programs. The lowest two bits say how little they are trusted.
pub const PROGRAM_DATA: u16 = 0x18 | 3;
pub const PROGRAM_CODE: u16 = 0x20 | 3;
const TASK_STATE: u16 = 0x28;

/// Which entry of the interrupt stack table critical faults use (1 to 7).
pub const CRITICAL_STACK: u8 = 1;

static CRITICAL_STACK_MEMORY: BootCell<Stack<{ 32 * 1024 }>> = BootCell::new(Stack::new());

pub fn critical_guard_page() -> u64 {
    CRITICAL_STACK_MEMORY.as_ptr() as u64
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

static TASK_STATE_SEGMENT: BootCell<TaskState> = BootCell::new(TaskState {
    reserved0: 0,
    privilege_stacks: [0; 3],
    reserved1: 0,
    interrupt_stacks: [0; 7],
    reserved2: 0,
    reserved3: 0,
    io_map_base: size_of::<TaskState>() as u16,
});

/// Null, code and data for the kernel, data and code for programs, and a task
/// state entry that takes two slots.
static TABLE: BootCell<[u64; 7]> = BootCell::new([
    0,
    0x00AF_9B00_0000_FFFF,
    0x00CF_9300_0000_FFFF,
    0x00CF_F300_0000_FFFF,
    0x00AF_FB00_0000_FFFF,
    0,
    0,
]);

/// Picks the stack for interrupts that arrive while a program runs.
///
/// # Safety
/// Interrupts must be off, and `top` must be the end of the running task's own
/// stack.
pub unsafe fn use_kernel_stack(top: u64) {
    // SAFETY: with interrupts off, nobody else uses this.
    unsafe { TASK_STATE_SEGMENT.get_mut().privilege_stacks[0] = top };
}

/// The operand of the `lgdt` and `lidt` instructions.
#[repr(C, packed)]
pub struct TablePointer {
    pub limit: u16,
    pub base: u64,
}

/// # Safety
/// Must be called once, on the only running CPU, with interrupts off.
pub unsafe fn init() {
    // SAFETY: the caller promises nothing else is using these tables.
    unsafe {
        let stack = top_of(&CRITICAL_STACK_MEMORY);
        TASK_STATE_SEGMENT.get_mut().interrupt_stacks[CRITICAL_STACK as usize - 1] = stack;

        let base = TASK_STATE_SEGMENT.as_ptr() as u64;
        let limit = size_of::<TaskState>() as u64 - 1;
        let table = TABLE.get_mut();
        table[5] = limit
            | (base & 0x00FF_FFFF) << 16
            | 0x89 << 40 // present, available 64-bit task state
            | (base >> 24 & 0xFF) << 56;
        table[6] = base >> 32;

        let pointer = TablePointer {
            limit: size_of::<[u64; 7]>() as u16 - 1,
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
            task = in(reg) TASK_STATE as u32,
            scratch = out(reg) _,
        );
    }
}

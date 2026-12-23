//! Everything specific to 64-bit x86 processors.

mod exceptions;
mod image;
pub mod interrupts;
pub mod paging;
pub mod port;
mod registers;
mod segments;
pub mod timer;

use crate::frames::FRAME_SIZE;
use crate::sync::BootCell;
use core::arch::asm;

/// Stacks grow down. The page below is not mapped, so that running out of stack
/// is an error instead of overwriting whatever comes before it.
#[repr(C, align(4096))]
struct Stack<const N: usize> {
    guard: [u8; FRAME_SIZE as usize],
    memory: [u8; N],
}

impl<const N: usize> Stack<N> {
    const fn new() -> Self {
        Self {
            guard: [0; FRAME_SIZE as usize],
            memory: [0; N],
        }
    }
}

static KERNEL_STACK: BootCell<Stack<{ 128 * 1024 }>> = BootCell::new(Stack::new());

fn top_of<const N: usize>(stack: &'static BootCell<Stack<N>>) -> u64 {
    stack.as_ptr() as u64 + size_of::<Stack<N>>() as u64
}

/// The name and guard page of every stack.
fn guard_pages() -> [(&'static str, u64); 2] {
    [
        ("kernel stack", KERNEL_STACK.as_ptr() as u64),
        ("critical stack", segments::critical_guard_page()),
    ]
}

/// Leaves the firmware's stack for good and calls `entry` on the kernel's own.
///
/// # Safety
/// Must be called once, with interrupts off.
pub unsafe fn enter_on_kernel_stack(entry: extern "sysv64" fn() -> !) -> ! {
    unsafe {
        asm!(
            "mov rsp, {stack}",
            "xor ebp, ebp",
            "call {entry}",
            "ud2",
            stack = in(reg) top_of(&KERNEL_STACK),
            entry = in(reg) entry,
            options(noreturn)
        )
    }
}

/// Replaces the firmware's segment and exception tables with our own.
///
/// # Safety
/// Must be called once, on the only running CPU, with interrupts off.
pub unsafe fn init() {
    // The firmware's exception table stops working once our segments are in
    // place, so have ours ready to load straight after.
    unsafe {
        exceptions::prepare();
        segments::init();
        exceptions::load();
    }
}

/// Makes sure that earlier writes reach the screen, and do not wait for more.
pub fn flush_writes() {
    // SAFETY: this only affects the order of writes.
    unsafe { asm!("sfence", options(nostack, preserves_flags)) };
}

pub fn disable_interrupts() {
    // SAFETY: turning interrupts off cannot break memory safety.
    unsafe { asm!("cli", options(nomem, nostack)) };
}

/// Stops this CPU for good.
pub fn halt() -> ! {
    loop {
        // SAFETY: with interrupts off, this only puts the CPU to sleep.
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}

/// Ends the virtual machine through QEMU's `isa-debug-exit` device. QEMU exits
/// with code 33 for success and 35 for failure.
pub fn exit_vm(success: bool) -> ! {
    // SAFETY: only test builds call this, and they run under QEMU.
    unsafe { port::write_u8(0xF4, if success { 0x10 } else { 0x11 }) };
    halt()
}

/// Checks that an exception reaches our handler and returns to this code.
pub fn self_test() {
    let before = exceptions::breakpoints_seen();
    let marker: u64 = 0x756E_6F4B_6572_6E65;
    let after_marker: u64;
    // SAFETY: the breakpoint handler returns with every register intact.
    unsafe { asm!("int3", inout("r12") marker => after_marker) };
    assert_eq!(exceptions::breakpoints_seen(), before + 1);
    assert_eq!(after_marker, marker, "registers must survive an exception");
}

/// Uses up the whole stack.
pub fn overflow_stack() -> ! {
    #[inline(never)]
    fn recurse(depth: u64) -> u64 {
        let filler = core::hint::black_box([depth; 32]);
        if depth == u64::MAX {
            return 0;
        }
        recurse(depth + 1) + filler[0]
    }
    unreachable!("the stack never ended: {}", recurse(0))
}

/// Reads an address that can never be valid, which raises a fault.
pub fn cause_fault() -> ! {
    // SAFETY: not safe at all, but the CPU stops the read and calls our handler.
    unsafe { asm!("mov rax, [{}]", in(reg) 0x8000_0000_0000_0000u64, out("rax") _) };
    unreachable!("the CPU allowed an invalid read")
}

//! Everything specific to 64-bit x86 processors.

pub mod context;
mod exceptions;
mod image;
pub mod interrupts;
pub mod paging;
pub mod port;
pub mod processors;
mod registers;
mod segments;
pub mod speed;
pub mod timer;

pub use exceptions::Frame;

use crate::memory::frames::FRAME_SIZE;
use crate::util::sync::BootCell;
use crate::util::text::Text;
use core::arch::asm;
use core::arch::x86_64::__cpuid;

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

/// How many tasks there can be at once, counting the kernel's own.
pub const MAX_TASKS: usize = 256;

type TaskStack = Stack<{ 64 * 1024 }>;

/// One for each task, except that the first one stays on `KERNEL_STACK`.
static TASK_STACKS: BootCell<[TaskStack; MAX_TASKS - 1]> =
    BootCell::new([const { TaskStack::new() }; MAX_TASKS - 1]);

fn task_stacks() -> impl Iterator<Item = u64> {
    let first = TASK_STACKS.as_ptr() as u64;
    (0..MAX_TASKS as u64 - 1).map(move |i| first + i * size_of::<TaskStack>() as u64)
}

/// The end of the stack that a task uses inside the kernel.
pub fn task_stack_top(task: usize) -> u64 {
    match task.checked_sub(1).and_then(|i| task_stacks().nth(i)) {
        Some(stack) => stack + size_of::<TaskStack>() as u64,
        None => top_of(&KERNEL_STACK),
    }
}

/// The name and guard page of every stack.
fn guard_pages() -> impl Iterator<Item = (&'static str, u64)> {
    core::iter::once(("kernel stack", KERNEL_STACK.as_ptr() as u64))
        .chain(segments::critical_guard_pages().map(|stack| ("critical stack", stack)))
        .chain(task_stacks().map(|stack| ("stack of a task", stack)))
        .chain(processors::idle_guard_pages().map(|stack| ("idle stack", stack)))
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
        segments::init(0);
        exceptions::load();
    }
}

/// The name of this processor.
pub fn name() -> Text {
    if __cpuid(0x8000_0000).eax < 0x8000_0004 {
        return Text::new("unknown".chars());
    }
    let bytes = (0x8000_0002..=0x8000_0004).flat_map(|part| {
        let part = __cpuid(part);
        [part.eax, part.ebx, part.ecx, part.edx]
            .into_iter()
            .flat_map(u32::to_le_bytes)
    });
    Text::new(bytes.take_while(|&byte| byte != 0).map(char::from))
}

/// A number that nobody can guess, if the processor can make those.
pub fn random_number() -> Option<u64> {
    const CAN_MAKE_THEM: u32 = 1 << 30;
    const TRIES: u32 = 10;

    if __cpuid(1).ecx & CAN_MAKE_THEM == 0 {
        return None;
    }
    (0..TRIES).find_map(|_| {
        let (number, is_ready): (u64, u8);
        // SAFETY: the processor has this instruction, which only changes these.
        unsafe {
            asm!(
                "rdrand {number}",
                "setc {is_ready}",
                number = out(reg) number,
                is_ready = out(reg_byte) is_ready,
                options(nomem, nostack)
            );
        }
        (is_ready != 0).then_some(number)
    })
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

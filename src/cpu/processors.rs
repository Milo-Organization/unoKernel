//! Using all processors of the device, and not only the one that it starts with.
//! To the kernel, every thread of a core is a processor of its own.
//!
//! Programs run on all of them at once. The kernel itself runs on one of them at
//! a time, because most of it expects to be alone. Whoever wants to run a part of
//! the kernel has to call `enter_kernel` first, and a program that is on its way
//! into the kernel waits there. Interrupt handlers are the exception, so they
//! only use what is safe without that.

use super::interrupts::{self, Interrupt};
use super::{Stack, context, exceptions, paging, segments, timer};
use crate::boot::acpi::Hardware;
use crate::boot::uefi::{BootInfo, MemoryKind};
use crate::memory::frames::{FRAME_SIZE, FrameAllocator};
use crate::process::task;
use crate::util::sync::BootCell;
use core::arch::{asm, naked_asm};
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use core::{hint, ptr};

/// How many the kernel can use. Further ones stay off.
pub const MAX_PROCESSORS: usize = 64;

/// What the kernel knows about a processor. They start at 0, which is the one
/// that the firmware started the kernel on.
#[repr(C)]
pub struct Processor {
    /// Where the running program's system calls put their data.
    pub kernel_stack: AtomicU64,
    /// Keeps the program's own stack for a moment.
    pub program_stack: AtomicU64,
    /// The place of the running task, or `task::NONE`.
    pub task: AtomicUsize,
    /// Where `task::idle` goes on.
    pub idle_stack: AtomicU64,
    /// Is it asleep, or about to be?
    idle: AtomicBool,
    running: AtomicBool,
    /// It still has to forget pages that are gone.
    has_old_pages: AtomicBool,
    /// The number that interrupts for it have to go to.
    id: AtomicU32,
    pub ticks: AtomicU64,
    /// When its timer comes next, in microseconds, or zero if that is not known.
    pub alarm: AtomicU64,
    /// The timer is set to something else than the time between two ticks.
    pub is_uneven: AtomicBool,
    /// It runs slowly to save power, and `speed` knows how it was before.
    pub is_slow: AtomicBool,
    pub normal_speed: AtomicU64,
}

// `system_call_entry` uses these numbers.
const _: () = {
    assert!(core::mem::offset_of!(Processor, kernel_stack) == 0);
    assert!(core::mem::offset_of!(Processor, program_stack) == 8);
};

static PROCESSORS: [Processor; MAX_PROCESSORS] = [const {
    Processor {
        kernel_stack: AtomicU64::new(0),
        program_stack: AtomicU64::new(0),
        task: AtomicUsize::new(task::NONE),
        idle_stack: AtomicU64::new(0),
        idle: AtomicBool::new(false),
        running: AtomicBool::new(false),
        has_old_pages: AtomicBool::new(false),
        id: AtomicU32::new(0),
        ticks: AtomicU64::new(0),
        alarm: AtomicU64::new(0),
        is_uneven: AtomicBool::new(false),
        is_slow: AtomicBool::new(false),
        normal_speed: AtomicU64::new(0),
    }
}; MAX_PROCESSORS];

type IdleStack = Stack<{ 32 * 1024 }>;

/// For the time when there is nothing to do.
static IDLE_STACKS: BootCell<[IdleStack; MAX_PROCESSORS]> =
    BootCell::new([const { IdleStack::new() }; MAX_PROCESSORS]);

pub fn idle_guard_pages() -> impl Iterator<Item = u64> {
    let first = IDLE_STACKS.as_ptr() as u64;
    (0..MAX_PROCESSORS as u64).map(move |i| first + i * size_of::<IdleStack>() as u64)
}

pub fn idle_stack_top(index: usize) -> u64 {
    IDLE_STACKS.as_ptr() as u64 + ((index + 1) * size_of::<IdleStack>()) as u64
}

/// The number of the processor that runs this. A task can move to another one
/// whenever it waits.
pub fn index() -> usize {
    segments::processor_index()
}

pub fn this() -> &'static Processor {
    &PROCESSORS[index()]
}

fn all_running() -> impl Iterator<Item = &'static Processor> {
    PROCESSORS
        .iter()
        .filter(|processor| processor.running.load(Ordering::Relaxed))
}

/// How many processors are in use.
pub fn count() -> usize {
    all_running().count()
}

/// The lock around the kernel. It is fair, because everyone gets a number and
/// has to wait for it. The first processor has the first number from the start.
static NEXT_NUMBER: AtomicU32 = AtomicU32::new(1);
static CALLED_NUMBER: AtomicU32 = AtomicU32::new(0);

/// Waits until no other processor runs the kernel. Interrupts are on for that
/// time, because the other one could be waiting for what they bring. Afterwards
/// they are as they were.
pub fn enter_kernel() {
    let number = NEXT_NUMBER.fetch_add(1, Ordering::Relaxed);
    let is_called = || CALLED_NUMBER.load(Ordering::Acquire) == number;
    if !is_called() {
        context::with_interrupts(|| {
            while !is_called() {
                hint::spin_loop();
            }
        });
    }
}

/// Lets other processors run the kernel. This one has to be running it.
pub fn leave_kernel() {
    CALLED_NUMBER.fetch_add(1, Ordering::Release);
}

/// Gives the others a turn, if any of them are waiting for one.
pub fn share_kernel() {
    let next = NEXT_NUMBER.load(Ordering::Relaxed);
    if next.wrapping_sub(CALLED_NUMBER.load(Ordering::Relaxed)) > 1 {
        leave_kernel();
        enter_kernel();
    }
}

/// Whether another processor sleeps and has its timer set to this time or earlier, in
/// microseconds.
pub fn is_other_awake_at(until: u64) -> bool {
    let me = index();
    let mut others = (0..).zip(&PROCESSORS).filter(|&(i, _)| i != me);
    others.any(|(_, processor)| {
        let alarm = processor.alarm.load(Ordering::Relaxed);
        processor.idle.load(Ordering::Relaxed) && alarm != 0 && alarm <= until
    })
}

/// Says whether this processor is about to sleep. After `true`, it has to look
/// for work once more, because `wake_one` only knows about it from then on.
pub fn set_idle(idle: bool) {
    this().idle.store(idle, Ordering::SeqCst);
}

/// Wakes a processor that sleeps, if there is one. Interrupt handlers may call
/// this.
pub fn wake_one() {
    let me = this();
    // This one looks for work after the interrupt that it is handling.
    if me.idle.swap(false, Ordering::SeqCst) {
        return;
    }
    for processor in all_running() {
        if processor.idle.swap(false, Ordering::SeqCst) {
            // SAFETY: a processor only goes to sleep when all of this is set up.
            unsafe { interrupts::send(processor.id.load(Ordering::Relaxed), Interrupt::Wake) };
            return;
        }
    }
}

/// Makes other processors forget what they know about pages of programs, if they
/// run a task that is in a place for which `uses` is true. Returns when they have
/// done that.
pub fn forget_pages(uses: impl Fn(usize) -> bool) {
    let me = index();
    let others = || {
        let all = PROCESSORS.iter().enumerate();
        all.filter(|&(i, processor)| i != me && processor.running.load(Ordering::Relaxed))
            .map(|(_, processor)| processor)
    };
    for processor in others() {
        if uses(processor.task.load(Ordering::Relaxed)) {
            processor.has_old_pages.store(true, Ordering::SeqCst);
            // SAFETY: the processor is running, so all of this is set up.
            unsafe { interrupts::send(processor.id.load(Ordering::Relaxed), Interrupt::Forget) };
        }
    }
    // None of them runs the kernel, so they all accept interrupts.
    for processor in others() {
        while processor.has_old_pages.load(Ordering::SeqCst) {
            hint::spin_loop();
        }
    }
}

/// Called by the interrupt handler that `forget_pages` causes to run.
pub fn on_forget() {
    paging::forget_pages();
    this().has_old_pages.store(false, Ordering::SeqCst);
}

/// Stops all others, wherever they are. They cannot be started again.
pub fn stop_others() {
    if count() > 1 {
        // SAFETY: there are others, so the interrupt controllers are set up.
        unsafe { interrupts::stop_others() };
    }
}

/// Remembers the first processor.
///
/// # Safety
/// Must be called once, after `interrupts::init`.
pub unsafe fn init() {
    let first = &PROCESSORS[0];
    // SAFETY: the caller promises that this is set up.
    first
        .id
        .store(unsafe { interrupts::own_id() }, Ordering::Relaxed);
    first.running.store(true, Ordering::Relaxed);
}

/// The processor that may start now, or zero. Whoever takes the number out is
/// that processor. One that comes too late finds nothing, and stays off.
static STARTING: AtomicU32 = AtomicU32::new(0);
static STARTING_STACK: AtomicU64 = AtomicU64::new(0);

/// Where `first_steps` finds what it needs, from the start of its page.
const START_DATA: u64 = 0x800;

#[repr(C)]
struct StartData {
    cr4: u32,
    cr3: u32,
    /// The size of the segment table, and the address in the next two.
    table_pointer: [u16; 3],
    /// The address of `last_step`, and its segment.
    target: [u16; 3],
    table: [u64; 3],
    /// Code that jumps to `begin`, which is too far away for a processor that
    /// is not in 64-bit mode yet.
    last_step: [u8; 12],
}

const _: () = {
    assert!(core::mem::offset_of!(StartData, table_pointer) == 8);
    assert!(core::mem::offset_of!(StartData, target) == 14);
};

/// Every processor starts in the 16-bit mode of the first PCs, at the start of a
/// page below 1 MiB. This gets it to 64 bits in one go.
///
/// It runs as a copy, so it cannot refer to anything outside of its page.
#[unsafe(naked)]
unsafe extern "sysv64" fn first_steps() {
    naked_asm!(
        ".code16",
        "cli",
        "cld",
        "mov ax, cs",
        "mov ds, ax",
        "mov eax, dword ptr [0x800]",
        "mov cr4, eax",
        "mov eax, dword ptr [0x804]",
        "mov cr3, eax",
        // Allow 64-bit mode, and pages that are not for code.
        "mov ecx, 0xC0000080",
        "mov eax, 0x900",
        "xor edx, edx",
        "wrmsr",
        "lgdt [0x808]",
        // Turn on protection and paging, which also turns on 64-bit mode.
        "mov eax, 0x80010033",
        "mov cr0, eax",
        // Load the code segment by jumping to `target`, with a 32-bit address.
        ".byte 0x66, 0xFF, 0x2E, 0x0E, 0x08",
        ".code64",
    )
}

const FIRST_STEPS_SIZE: usize = 128;

/// Continues in the kernel, with a stack.
#[unsafe(naked)]
unsafe extern "sysv64" fn begin() {
    naked_asm!(
        "xor edi, edi",
        "xchg dword ptr [rip + {starting}], edi",
        "test edi, edi",
        "jz 2f",
        "mov rsp, [rip + {stack}]",
        "xor ebp, ebp",
        "call {main}",
        "2:",
        "cli",
        "hlt",
        "jmp 2b",
        starting = sym STARTING,
        stack = sym STARTING_STACK,
        main = sym main,
    )
}

/// The first thing that any processor but the first one does in the kernel.
extern "sysv64" fn main(index: usize) -> ! {
    // SAFETY: this is a processor that has just started, and the first one has
    // set up everything that they share.
    unsafe {
        paging::use_here();
        segments::init(index);
        exceptions::load();
        interrupts::start_here();
        context::init(&PROCESSORS[index]);
        timer::start_here();
    }
    PROCESSORS[index].running.store(true, Ordering::Release);
    enter_kernel();
    task::idle()
}

/// Two pages below 1 MiB that are free.
fn find_low_pages(info: &BootInfo) -> Option<[u64; 2]> {
    /// Above this, PCs have other things than memory.
    const END: u64 = 0xA_0000;

    let mut pages = info
        .memory_map
        .regions()
        .filter(|region| matches!(region.kind, MemoryKind::Free | MemoryKind::Reclaimable))
        .flat_map(|region| {
            let end = region.start + region.pages.min(END / FRAME_SIZE) * FRAME_SIZE;
            (region.start..end.min(END)).step_by(FRAME_SIZE as usize)
        })
        // There is nothing at page 0, to catch null pointers.
        .filter(|&page| page != 0);
    Some([pages.next()?, pages.next()?])
}

/// Starts all other processors.
///
/// # Safety
/// Must be called once, after `init` and `task::init`. `info` and `hardware` must
/// describe this machine.
pub unsafe fn start_others(
    info: &BootInfo,
    hardware: &Hardware,
    frames: &mut FrameAllocator,
) -> Result<(), &'static str> {
    let me = this().id.load(Ordering::Relaxed);
    let others = || hardware.processors().filter(|&id| id != me);
    if others().next().is_none() {
        return Ok(());
    }
    let [code, root] = find_low_pages(info).ok_or("there is no free memory below 1 MiB")?;
    // SAFETY: the kernel never uses memory below 1 MiB otherwise, and the caller
    // promises that the rest is set up.
    unsafe {
        prepare_first_steps(code, root);
        paging::prepare_start(code, root, frames)
            .map_err(|_| "could not map their first instructions")?;
        for id in others() {
            interrupts::send(id, Interrupt::Reset);
        }
        timer::wait_exactly(10_000);
        for (index, id) in (1..MAX_PROCESSORS).zip(others()) {
            start(index, id, code);
        }
    }
    Ok(())
}

/// # Safety
/// Both pages must be free, and below 1 MiB.
unsafe fn prepare_first_steps(code: u64, root: u64) {
    let data = code + START_DATA;
    let table = data + core::mem::offset_of!(StartData, table) as u64;
    let last_step = data + core::mem::offset_of!(StartData, last_step) as u64;
    let halves = |address: u64| [address as u16, (address >> 16) as u16];
    let [table_low, table_high] = halves(table);
    let [target_low, target_high] = halves(last_step);

    // This puts the address into a register, and jumps to it.
    let mut jump = [0x48, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xE0];
    jump[2..10].copy_from_slice(&(begin as *const () as u64).to_le_bytes());
    // SAFETY: the caller promises that the pages are free. The code is shorter
    // than what this copies, but more code comes after it.
    unsafe {
        ptr::copy_nonoverlapping(
            first_steps as *const () as *const u8,
            code as *mut u8,
            FIRST_STEPS_SIZE,
        );
        (data as *mut StartData).write(StartData {
            cr4: paging::first_cr4(),
            cr3: root as u32,
            table_pointer: [size_of::<[u64; 3]>() as u16 - 1, table_low, table_high],
            target: [target_low, target_high, segments::KERNEL_CODE],
            table: segments::KERNEL_SEGMENTS,
            last_step: jump,
        });
    }
}

/// Starts one processor, and waits until it is ready. Broken ones stay off.
///
/// # Safety
/// The page `code` must be ready, and the processor with this `id` must have
/// been reset.
unsafe fn start(index: usize, id: u32, code: u64) {
    PROCESSORS[index].id.store(id, Ordering::Relaxed);
    STARTING_STACK.store(idle_stack_top(index), Ordering::Relaxed);
    STARTING.store(index as u32, Ordering::Release);

    let is_running = || PROCESSORS[index].running.load(Ordering::Acquire);
    let has_begun = || STARTING.load(Ordering::Relaxed) == 0;
    // Old processors sometimes miss the first one.
    for patience in [1_000, 100_000] {
        // SAFETY: the caller promises that the code is there.
        unsafe { interrupts::send(id, Interrupt::Start((code / FRAME_SIZE) as u8)) };
        if timer::wait_until(patience, has_begun) {
            break;
        }
    }
    if STARTING.swap(0, Ordering::AcqRel) == 0 {
        // It has taken the stack, so nothing else may happen before it is done.
        timer::wait_until(1_000_000, is_running);
    }
}

/// Reads the task register, which is different on each processor.
pub fn read_task_register() -> u16 {
    let selector: u16;
    // SAFETY: this has no side effects.
    unsafe { asm!("str {:x}", out(reg) selector, options(nomem, nostack, preserves_flags)) };
    selector
}

/// Checks that all processors work, and that only one of them is in the kernel.
pub fn self_test(hardware: &Hardware) {
    assert_eq!(count(), hardware.processors().count().min(MAX_PROCESSORS));
    let numbers = NEXT_NUMBER
        .load(Ordering::Relaxed)
        .wrapping_sub(CALLED_NUMBER.load(Ordering::Relaxed));
    assert!(numbers >= 1, "this processor runs the kernel");

    let ticks = || {
        PROCESSORS
            .each_ref()
            .map(|p| p.ticks.load(Ordering::Relaxed))
    };
    let before = ticks();
    task::sleep(600);
    let after = ticks();
    for index in 0..count() {
        // They all wake up now and then, but not all the time.
        let passed = after[index] - before[index];
        assert!((1..=200).contains(&passed), "{index} had {passed} ticks");
    }
    // Nobody has to wait for a tick.
    let start = timer::microseconds();
    (0..20).for_each(|_| task::sleep(3));
    let passed = timer::microseconds() - start;
    assert!(
        (55_000..150_000).contains(&passed),
        "60 ms took {passed} us"
    );
}

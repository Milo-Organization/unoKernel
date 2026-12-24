//! Hardware interrupts: how devices get the CPU's attention.
//!
//! Every CPU has a local APIC, which delivers interrupts to it and has a timer.
//! I/O APICs take the signals from devices and pass them on.
//!
//! Handlers can run in between any two instructions of the kernel, so they must
//! not wait for a lock. They only leave a note for a task. They also run while
//! another processor runs the kernel.

use super::{context, paging, port, processors, registers};
use crate::boot::acpi::{Hardware, IoApic, Line};
use crate::memory::frames::FrameAllocator;
use core::arch::asm;
use core::arch::x86_64::__cpuid;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

// Interrupt numbers. The CPU keeps the first 32 for exceptions.
pub const TIMER: usize = 0x20;
pub const KEYBOARD: usize = 0x21;
pub const MOUSE: usize = 0x22;
/// From another processor, which has work for this one.
pub const WAKE: usize = 0x23;
/// From another processor, which has removed pages of a program.
pub const FORGET: usize = 0x24;
const APIC_ERROR: usize = 0xFE;
/// Sent when an interrupt goes away before the CPU could take it.
pub const SPURIOUS: usize = 0xFF;
/// Stands for every number that nothing should use.
pub const UNEXPECTED: usize = 0x100;

const MASKED: u32 = 1 << 16;

// Registers of the local APIC.
const ID: u32 = 0x20;
const TASK_PRIORITY: u32 = 0x80;
const END_OF_INTERRUPT: u32 = 0xB0;
const SPURIOUS_VECTOR: u32 = 0xF0;
const COMMAND: u32 = 0x300;
const COMMAND_TARGET: u32 = 0x310;
pub const TIMER_VECTOR: u32 = 0x320;
const OLD_CONTROLLER_VECTOR: u32 = 0x350;
const ERROR_VECTOR: u32 = 0x370;
pub const TIMER_START: u32 = 0x380;
pub const TIMER_COUNT: u32 = 0x390;
pub const TIMER_DIVIDER: u32 = 0x3E0;

const APIC_BASE: u32 = 0x1B;
const APIC_ENABLED: u64 = 1 << 11;
const X2APIC_ENABLED: u64 = 1 << 10;

/// Where the local APIC's registers are in memory, or zero in the newer x2APIC
/// mode, where they are model-specific registers.
static LOCAL_APIC: AtomicU64 = AtomicU64::new(0);
static UNEXPECTED_SEEN: AtomicUsize = AtomicUsize::new(0);

pub fn unexpected_seen() -> usize {
    UNEXPECTED_SEEN.load(Ordering::Relaxed)
}

/// # Safety
/// `init` must have found the local APIC.
pub unsafe fn read_apic(register: u32) -> u32 {
    unsafe {
        match LOCAL_APIC.load(Ordering::Relaxed) {
            0 => registers::read(0x800 + register / 16) as u32,
            base => ((base + u64::from(register)) as *const u32).read_volatile(),
        }
    }
}

/// # Safety
/// `init` must have found the local APIC, and the value must make sense for it.
pub unsafe fn write_apic(register: u32, value: u32) {
    unsafe {
        match LOCAL_APIC.load(Ordering::Relaxed) {
            0 => registers::write(0x800 + register / 16, value.into()),
            base => ((base + u64::from(register)) as *mut u32).write_volatile(value),
        }
    }
}

/// Called for every interrupt that is not an exception.
pub fn handle(vector: usize) {
    match vector {
        TIMER => {
            super::timer::tick();
            // One is enough for this.
            if processors::index() == 0 {
                crate::console::log::move_bar(super::timer::milliseconds());
            }
        }
        // Its only purpose is to end the sleep.
        WAKE => {}
        FORGET => processors::on_forget(),
        KEYBOARD | MOUSE => crate::drivers::ps2::on_interrupt(),
        // This one must not be answered.
        SPURIOUS => return,
        _ => {
            UNEXPECTED_SEEN.fetch_add(1, Ordering::Relaxed);
        }
    }
    // SAFETY: interrupts only arrive once the local APIC is set up.
    unsafe { write_apic(END_OF_INTERRUPT, 0) };
}

/// Sets up the interrupt controllers, with every device silent. Interrupts stay
/// off until `enable`.
///
/// # Safety
/// Must be called once, on the only running CPU, after `paging::init`, with
/// interrupts off. `hardware` must describe this machine.
pub unsafe fn init(hardware: &Hardware, frames: &mut FrameAllocator) -> Result<(), &'static str> {
    // SAFETY: the caller promises that these devices exist and are ours.
    unsafe {
        silence_old_controller();
        map_local_apic(frames)?;
        start_here();
        for io_apic in hardware.io_apics.iter().flatten() {
            paging::map_device(io_apic.address, 0x20, frames)
                .map_err(|_| "could not map an I/O APIC")?;
            for line in 0..io_apic.lines() {
                io_apic.write(0x10 + line * 2, MASKED);
            }
        }
    }
    Ok(())
}

/// The interrupt controller of the first PCs is still there, and starts out
/// using the numbers of CPU exceptions. Move it out of the way and turn it off.
///
/// # Safety
/// Nothing else may use the controller.
unsafe fn silence_old_controller() {
    // Start setup, first interrupt number, how the two chips are connected,
    // mode, and finally a mask that blocks everything.
    let steps = [
        (0x20, 0x11),
        (0xA0, 0x11),
        (0x21, 0xE0),
        (0xA1, 0xE8),
        (0x21, 0x04),
        (0xA1, 0x02),
        (0x21, 0x01),
        (0xA1, 0x01),
        (0x21, 0xFF),
        (0xA1, 0xFF),
    ];
    for (port, value) in steps {
        // SAFETY: these are the standard ports, and the caller owns them. The
        // write to an unused port gives slow hardware time.
        unsafe {
            port::write_u8(port, value);
            port::write_u8(0x80, 0);
        }
    }
}

/// Finds out how to reach the local APIC. That is the same on every processor,
/// but each of them reaches its own.
///
/// # Safety
/// The same as for `init`.
unsafe fn map_local_apic(frames: &mut FrameAllocator) -> Result<(), &'static str> {
    let features = __cpuid(1);
    if features.edx & 1 << 9 == 0 {
        return Err("this CPU has no local APIC");
    }
    if features.ecx & 1 << 21 != 0 {
        return Ok(());
    }
    // SAFETY: the CPU has a local APIC, so it has this register, which says where
    // the others are.
    unsafe {
        let base = registers::read(APIC_BASE) & 0x000F_FFFF_FFFF_F000;
        paging::map_device(base, 0x1000, frames).map_err(|_| "could not map the local APIC")?;
        LOCAL_APIC.store(base, Ordering::Relaxed);
    }
    Ok(())
}

/// Turns on the local APIC of this processor.
///
/// # Safety
/// Interrupts must be off, and `map_local_apic` must have succeeded.
pub unsafe fn start_here() {
    // SAFETY: the caller promises that there is one. Modes have to be turned on
    // one after the other.
    unsafe {
        let state = registers::read(APIC_BASE) | APIC_ENABLED;
        registers::write(APIC_BASE, state);
        if !is_in_memory() {
            registers::write(APIC_BASE, state | X2APIC_ENABLED);
        }

        write_apic(TASK_PRIORITY, 0); // accept everything
        write_apic(TIMER_VECTOR, MASKED);
        write_apic(OLD_CONTROLLER_VECTOR, MASKED);
        write_apic(ERROR_VECTOR, APIC_ERROR as u32);
        write_apic(SPURIOUS_VECTOR, 1 << 8 | SPURIOUS as u32); // bit 8: on
    }
}

fn is_in_memory() -> bool {
    LOCAL_APIC.load(Ordering::Relaxed) != 0
}

/// The number of this processor, as the interrupt controllers know it.
///
/// # Safety
/// `init` must have found the local APIC.
pub unsafe fn own_id() -> u32 {
    let id = unsafe { read_apic(ID) };
    if is_in_memory() { id >> 24 } else { id }
}

/// What processors can send to each other.
#[derive(Clone, Copy)]
pub enum Interrupt {
    Wake,
    Forget,
    /// Makes the other one wait for `Start`.
    Reset,
    /// Lets it run the code in a page below 1 MiB.
    Start(u8),
}

const ASSERT: u32 = 1 << 14;

/// # Safety
/// `init` must have succeeded. `Reset` and `Start` must be for a processor that
/// is not in use, and the page must have code for it.
pub unsafe fn send(id: u32, interrupt: Interrupt) {
    let command = match interrupt {
        Interrupt::Wake => WAKE as u32,
        Interrupt::Forget => FORGET as u32,
        Interrupt::Reset => 0b101 << 8,
        Interrupt::Start(page) => 0b110 << 8 | u32::from(page),
    };
    // SAFETY: the caller promises that this is fine.
    unsafe { send_command(id, command | ASSERT) };
}

/// Interrupts all other processors in a way that they cannot refuse. During a
/// panic, that stops them.
///
/// # Safety
/// `init` must have succeeded.
pub unsafe fn stop_others() {
    const TO_OTHERS: u32 = 0b11 << 18;
    const NON_MASKABLE: u32 = 0b100 << 8;
    // SAFETY: the caller promises that everything is set up.
    unsafe { send_command(0, TO_OTHERS | NON_MASKABLE | ASSERT) };
}

/// # Safety
/// `init` must have succeeded, and the command must make sense.
unsafe fn send_command(id: u32, command: u32) {
    const IS_BUSY: u32 = 1 << 12;
    // An interrupt handler could send one too, between the two steps.
    context::without_interrupts(|| unsafe {
        if is_in_memory() {
            write_apic(COMMAND_TARGET, id << 24);
            write_apic(COMMAND, command);
            while read_apic(COMMAND) & IS_BUSY != 0 {
                core::hint::spin_loop();
            }
        } else {
            // What was written to memory before has to be there for the other
            // one. Writing this register does not wait for that by itself.
            asm!("mfence", "lfence", options(nostack, preserves_flags));
            let register = 0x800 + COMMAND / 16;
            registers::write(register, u64::from(id) << 32 | u64::from(command));
        }
    });
}

impl IoApic {
    // It has two registers: one picks what the other one shows.

    /// # Safety
    /// `init` must have mapped this I/O APIC.
    unsafe fn read(&self, register: u32) -> u32 {
        unsafe {
            (self.address as *mut u32).write_volatile(register);
            ((self.address + 0x10) as *const u32).read_volatile()
        }
    }

    /// # Safety
    /// `init` must have mapped this I/O APIC.
    unsafe fn write(&self, register: u32, value: u32) {
        unsafe {
            (self.address as *mut u32).write_volatile(register);
            ((self.address + 0x10) as *mut u32).write_volatile(value);
        }
    }

    /// # Safety
    /// `init` must have mapped this I/O APIC.
    unsafe fn lines(&self) -> u32 {
        (unsafe { self.read(1) } >> 16 & 0xFF) + 1
    }
}

/// Lets a device interrupt this processor.
///
/// # Safety
/// `init` must have succeeded with the same `hardware`.
pub unsafe fn connect(hardware: &Hardware, line: Line, vector: usize) -> Result<(), &'static str> {
    // SAFETY: the caller promises that everything is set up.
    unsafe {
        let (io_apic, index) = hardware
            .io_apics
            .iter()
            .flatten()
            .find_map(|io_apic| {
                let index = line.number.checked_sub(io_apic.first_line)?;
                (index < io_apic.lines()).then_some((io_apic, index))
            })
            .ok_or("no I/O APIC has this interrupt line")?;

        let id = own_id();
        if id > 0xFF {
            return Err("the number of this CPU is too high for an I/O APIC");
        }

        let wiring = u32::from(line.active_low) << 13 | u32::from(line.level_triggered) << 15;
        let register = 0x10 + index * 2;
        // The second half turns it on, so it goes last.
        io_apic.write(register + 1, id << 24);
        io_apic.write(register, vector as u32 | wiring);
    }
    Ok(())
}

/// Starts accepting interrupts.
///
/// # Safety
/// The exception table and, unless every device is silent, the interrupt
/// controllers must be set up.
pub unsafe fn enable() {
    unsafe { asm!("sti", options(nostack)) };
}

/// Sleeps until the next interrupt. If one came in while they were off, that
/// ends the sleep at once, because the CPU only takes it after `hlt` has started.
///
/// # Safety
/// The same as for `enable`. Interrupts must be off, and are off afterwards.
pub unsafe fn sleep() {
    unsafe { asm!("sti", "hlt", "cli", options(nostack)) };
}

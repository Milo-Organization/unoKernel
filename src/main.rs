//! unoKernel: the kernel used in the miloOS project.
//!
//! The firmware loads this file as a UEFI application. `efi_main` collects what
//! the kernel needs to know, shuts the firmware down, and hands over to
//! `kernel_main`, which never returns.

#![no_std]
#![no_main]

mod acpi;
mod cpu;
mod frames;
mod keyboard;
mod log;
mod screen;
mod serial;
mod sync;
mod uefi;

use core::panic::PanicInfo;
use sync::{BootCell, SpinLock};

static BOOT_INFO: BootCell<Option<uefi::BootInfo>> = BootCell::new(None);
static FRAMES: SpinLock<frames::FrameAllocator> = SpinLock::new(frames::FrameAllocator::new());

#[unsafe(export_name = "efi_main")]
extern "efiapi" fn efi_main(image: uefi::Handle, table: *const uefi::SystemTable) -> uefi::Status {
    serial::init();
    // SAFETY: the firmware passes a valid image handle and system table.
    let info = match unsafe { uefi::take_over(image, table) } {
        Ok(info) => info,
        Err(status) => {
            println!("boot failed: the firmware returned {status:#x}");
            return status;
        }
    };
    // From here on the firmware is gone and interrupts are off.
    // SAFETY: only this CPU is running and nothing has read BOOT_INFO yet.
    unsafe {
        *BOOT_INFO.get_mut() = Some(info);
        cpu::enter_on_kernel_stack(kernel_main)
    }
}

extern "sysv64" fn kernel_main() -> ! {
    // SAFETY: runs once, on the only CPU, with interrupts off.
    unsafe { cpu::init() };

    let info = BOOT_INFO.get().as_ref().expect("boot info is set");
    if let Some(framebuffer) = info.framebuffer {
        // SAFETY: the firmware described this framebuffer, and it stays mapped.
        unsafe { log::start_console(framebuffer) };
    }

    println!("unoKernel {}", env!("CARGO_PKG_VERSION"));
    match info.framebuffer {
        Some(fb) => println!("screen: {}x{}", fb.width, fb.height),
        None => println!("screen: none, using serial only"),
    }

    let hardware = info
        .acpi
        .ok_or("the firmware has no ACPI tables")
        // SAFETY: the firmware gave us the address. Its page tables, which map
        // all of its memory, are still in use.
        .and_then(|root| unsafe { acpi::read_hardware(root) });

    let (free, total) = {
        let mut frames = FRAMES.lock();
        let regions = info.memory_map.regions();
        // SAFETY: free memory is unused, and still identity mapped by the page
        // tables the firmware left behind.
        unsafe { frames.init(regions.clone()) }.expect("memory setup failed");
        // SAFETY: runs once, and `info` came from the firmware.
        unsafe { cpu::paging::init(info, &mut frames) }.expect("page table setup failed");
        // SAFETY: the kernel has its own page tables, stack and CPU tables now,
        // so nothing of the firmware's is left in use.
        unsafe { frames.reclaim(regions) }.expect("memory is reclaimed once");
        (frames.free_frames(), frames.total_frames())
    };
    println!(
        "memory: {} MiB free of {} MiB usable",
        free * frames::FRAME_SIZE as usize / (1024 * 1024),
        total * frames::FRAME_SIZE as usize / (1024 * 1024),
    );

    // SAFETY: runs once, with interrupts off and our own page tables in use.
    match hardware.and_then(|hardware| unsafe { start_devices(&hardware) }.map(|()| hardware)) {
        Ok(hardware) => {
            if cfg!(feature = "self-test") {
                self_test(info, &hardware);
            }
            println!("ready");
            echo_keys()
        }
        Err(problem) => panic!("cannot use interrupts: {problem}"),
    }
}

/// Turns on interrupts, the timer and the keyboard. The kernel can go on without
/// the last two.
///
/// # Safety
/// Must be called once, with interrupts off, after the page tables are set up.
unsafe fn start_devices(hardware: &acpi::Hardware) -> Result<(), &'static str> {
    use cpu::{interrupts, timer};
    // SAFETY: the caller's promise covers all of these, and they run in order.
    unsafe {
        interrupts::init(hardware, &mut FRAMES.lock())?;
        match timer::init(hardware.pm_timer) {
            Ok(()) => println!("timer: {} ticks per second", timer::TICKS_PER_SECOND),
            Err(problem) => println!("timer: none, {problem}"),
        }
        let keyboard = interrupts::connect(hardware, hardware.keyboard, interrupts::KEYBOARD)
            .and_then(|()| keyboard::init());
        match keyboard {
            Ok(()) => println!("keyboard: ready"),
            Err(problem) => println!("keyboard: none, {problem}"),
        }
        interrupts::enable();
    }
    Ok(())
}

/// Shows what is typed, until there is something better to do with it.
fn echo_keys() -> ! {
    // How much of the current line can be erased.
    let mut typed = 0;
    loop {
        while let Some(key) = keyboard::next_key() {
            match key {
                keyboard::Key::Character(character) => {
                    print!("{character}");
                    typed += 1;
                }
                keyboard::Key::Enter => {
                    println!();
                    typed = 0;
                }
                keyboard::Key::Backspace if typed > 0 => {
                    print!("\u{8}");
                    typed -= 1;
                }
                keyboard::Key::Backspace => {}
            }
        }
        log::show_cursor(cpu::timer::milliseconds() % 1000 < 500);
        cpu::interrupts::sleep_unless(keyboard::has_input);
    }
}

fn self_test(info: &uefi::BootInfo, hardware: &acpi::Hardware) -> ! {
    cpu::self_test();
    println!("test: exceptions ok");
    frames::self_test(&mut FRAMES.lock());
    println!("test: frames ok");
    cpu::paging::self_test(info, &mut FRAMES.lock());
    println!("test: paging ok");
    let frame = FRAMES.lock().allocate().expect("a frame is free");
    // SAFETY: we own the frame, and it is identity mapped.
    screen::self_test(unsafe { &mut *(frame.address() as *mut [u32; 1024]) });
    FRAMES.lock().free(frame);
    println!("test: screen ok");
    cpu::timer::self_test(hardware.pm_timer);
    println!("test: timer ok");
    keyboard::self_test();
    println!("test: keyboard ok");
    assert_eq!(cpu::interrupts::unexpected_seen(), 0);
    if cfg!(feature = "fault-test") {
        println!("test: causing a fault on purpose");
        cpu::cause_fault();
    }
    if cfg!(feature = "stack-test") {
        println!("test: using up the stack on purpose");
        cpu::overflow_stack();
    }
    println!("test: all passed");
    cpu::exit_vm(true)
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    cpu::disable_interrupts();
    log::start_panic();
    println!("\nKERNEL PANIC: {info}");
    if cfg!(feature = "self-test") {
        cpu::exit_vm(false);
    }
    cpu::halt()
}

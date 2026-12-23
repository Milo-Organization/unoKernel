//! unoKernel: the kernel used in the miloOS project.
//!
//! The firmware loads this file as a UEFI application. `efi_main` collects what
//! the kernel needs to know, shuts the firmware down, and hands over to
//! `kernel_main`, which never returns.

#![no_std]
#![no_main]

mod cpu;
mod frames;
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

    // SAFETY: conventional memory is unused and still identity mapped by the
    // page tables the firmware left behind.
    unsafe { FRAMES.lock().init(info.memory_map.regions()) }.expect("memory setup failed");
    let (free, total) = {
        let frames = FRAMES.lock();
        (frames.free_frames(), frames.total_frames())
    };
    println!(
        "memory: {} MiB free of {} MiB usable",
        free * frames::FRAME_SIZE as usize / (1024 * 1024),
        total * frames::FRAME_SIZE as usize / (1024 * 1024),
    );

    if cfg!(feature = "self-test") {
        self_test();
    }

    println!("ready");
    cpu::halt()
}

fn self_test() -> ! {
    cpu::self_test();
    println!("test: exceptions ok");
    frames::self_test(&mut FRAMES.lock());
    println!("test: frames ok");
    let frame = FRAMES.lock().allocate().expect("a frame is free");
    // SAFETY: we own the frame, and it is identity mapped.
    screen::self_test(unsafe { &mut *(frame.address() as *mut [u32; 1024]) });
    FRAMES.lock().free(frame);
    println!("test: screen ok");
    if cfg!(feature = "fault-test") {
        println!("test: causing a fault on purpose");
        cpu::cause_fault();
    }
    println!("test: all passed");
    cpu::exit_vm(true)
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    log::start_panic();
    println!("\nKERNEL PANIC: {info}");
    if cfg!(feature = "self-test") {
        cpu::exit_vm(false);
    }
    cpu::halt()
}

//! unoKernel: the kernel used in the miloOS project.
//!
//! The firmware loads this file as a UEFI application. `efi_main` collects what
//! the kernel needs to know, shuts the firmware down, and hands over to
//! `kernel_main`, which never returns.

#![no_std]
#![no_main]

use crate::storage::fat;
use crate::storage::files;
use crate::storage::install;
use crate::storage::unofs;
mod boot;
mod clock;
mod console;
mod cpu;
mod drivers;
mod input;
mod memory;
mod network;
mod power;
mod process;
mod shell;
mod storage;
mod users;
mod util;

use boot::{acpi, firmware, smbios, uefi};
use console::{log, screen};
use core::panic::PanicInfo;
use drivers::{disk, hid, i2c, ps2, serial, sound, usb};
use input::{keyboard, mouse, touchpad};
use memory::frames;
use process::{letters, program, task};
use uno_shared::abi;
use util::sync::{BootCell, SpinLock};
use util::{checksum, random};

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
        mouse::set_screen_size(framebuffer.width, framebuffer.height);
    }
    let logo = log::show_splash(info.files.logo);

    println!("unoKernel {}", env!("CARGO_PKG_VERSION"));
    match info.framebuffer {
        Some(fb) => println!("screen: {}x{}", fb.width, fb.height),
        None => println!("screen: none, using serial only"),
    }
    if let Err(problem) = logo {
        println!("logo: cannot use logo.png, {problem}");
    }

    let hardware = info
        .acpi
        .ok_or("the firmware has no ACPI tables")
        // SAFETY: the firmware gave us the address. Its page tables, which map
        // all of its memory, are still in use.
        .and_then(|root| unsafe { acpi::read_hardware(root) });
    // SAFETY: as above.
    let device = info
        .smbios
        .and_then(|entry| unsafe { smbios::read_device(entry) });
    // SAFETY: this runs once, and the address came from the firmware.
    unsafe {
        firmware::init(info.runtime_services);
        program::init(info.files.programs);
        letters::init(info.files.letters);
        install::init(info.files);
    }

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
    match hardware.and_then(|hardware| unsafe { start_devices(info, &hardware) }.map(|()| hardware))
    {
        Ok(hardware) => {
            let system = shell::System {
                info,
                hardware: &hardware,
                device,
            };
            if cfg!(feature = "self-test") {
                self_test(&system);
            }
            println!("ready, type \"help\" for a list of commands\n");
            shell::run(&system)
        }
        Err(problem) => panic!("cannot use interrupts: {problem}"),
    }
}

/// Turns on interrupts and starts the drivers. The kernel can go on without any
/// device, but it needs a timer for programs, disks and USB.
///
/// # Safety
/// Must be called once, with interrupts off, after the page tables are set up.
unsafe fn start_devices(
    info: &uefi::BootInfo,
    hardware: &acpi::Hardware,
) -> Result<(), &'static str> {
    use cpu::{interrupts, processors, timer};
    // SAFETY: the caller's promise covers all of these, and they run in order.
    unsafe {
        interrupts::init(hardware, &mut FRAMES.lock())?;
        processors::init();
        match timer::init(hardware.pm_timer) {
            Ok(()) => println!("timer: {} ticks per second", timer::TICKS_PER_SECOND),
            Err(problem) => println!("timer: none, {problem}"),
        }
        // Bytes from before that would keep new ones from causing interrupts.
        let connect = |line, vector| interrupts::connect(hardware, line, vector);
        let keyboard = connect(hardware.keyboard, interrupts::KEYBOARD);
        let mouse = connect(hardware.mouse, interrupts::MOUSE);
        let devices = ps2::init();
        for (name, device) in [
            ("keyboard", keyboard.and(devices.keyboard)),
            ("mouse", mouse.and(devices.mouse)),
        ] {
            match device {
                Ok(()) => println!("ps/2 {name}: ready"),
                Err(problem) => println!("ps/2 {name}: none, {problem}"),
            }
        }
        task::init();
        interrupts::enable();
    }
    if timer::is_running() {
        // SAFETY: tasks run, and `hardware` comes from this machine.
        match unsafe { processors::start_others(info, hardware, &mut FRAMES.lock()) } {
            Ok(()) => println!(
                "processors: {} of {} running",
                processors::count(),
                hardware.processors.count
            ),
            Err(problem) => println!("processors: 1 running, {problem}"),
        }
    }
    task::add_kernel_task("ps/2", ps2::run).map_err(|_| "there are too many tasks")?;
    if timer::is_running() {
        // SAFETY: tasks and the timer are running, and this runs once.
        unsafe {
            usb::init();
            disk::init();
            unofs::init();
            clock::init();
            power::saver::init();
            keyboard::init_layouts();
            sound::init();
            network::init(info.files.wifi_firmware);
            power::init(hardware);
        }
    }
    Ok(())
}

fn self_test(system: &shell::System) -> ! {
    let shell::System { info, hardware, .. } = system;
    assert_eq!(log::is_splashing(), info.framebuffer.is_some());
    log::end_splash();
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
    cpu::processors::self_test(hardware);
    println!("test: processors ok");
    keyboard::self_test();
    input::layouts::self_test();
    mouse::self_test();
    touchpad::self_test();
    ps2::self_test();
    println!("test: input ok");
    smbios::self_test();
    firmware::self_test();
    clock::self_test();
    println!("test: firmware ok");
    checksum::self_test();
    random::self_test();
    hid::self_test();
    i2c::self_test();
    usb::self_test();
    println!("test: usb ok");
    disk::self_test();
    println!("test: disks ok");
    unofs::self_test();
    fat::self_test();
    files::self_test();
    boot::entry::self_test();
    install::self_test();
    println!("test: unoFS ok");
    users::self_test();
    println!("test: users ok");
    sound::self_test();
    println!("test: sound ok");
    power::self_test();
    power::rest::self_test();
    println!("test: power ok");
    network::self_test(info.files.wifi_firmware);
    println!("test: network ok");
    program::self_test();
    process::background::self_test();
    println!("test: programs ok");
    shell::self_test(system);
    println!("test: shell ok");
    assert_eq!(cpu::interrupts::unexpected_seen(), 0);
    if cfg!(feature = "fault-test") {
        println!("test: causing a fault on purpose");
        cpu::cause_fault();
    }
    if cfg!(feature = "stack-test") {
        println!("test: using up the stack on purpose");
        cpu::overflow_stack();
    }
    if cfg!(feature = "poweroff-test") {
        shell::execute(system, "poweroff");
        cpu::exit_vm(false);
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

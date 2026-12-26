//! Commands about the device, its sound and its power.

use super::System;
use crate::boot::firmware::{self, Location};
use crate::clock;
use crate::cpu::processors;
use crate::memory::frames::FRAME_SIZE;
use crate::storage::unofs;
use crate::{
    FRAMES, cpu,
    drivers::{ps2, sound, usb},
    network, println,
};
use core::fmt;

pub(super) fn beep(frequency: &str) {
    let frequency = if frequency.is_empty() {
        Some(880)
    } else {
        frequency.parse().ok().filter(|f| (20..=20_000).contains(f))
    };
    match frequency.map(|frequency| sound::beep(frequency, 300)) {
        Some(Ok(())) => {}
        Some(Err(error)) => println!("cannot play sound: {error}"),
        None => println!("the frequency has to be from 20 to 20000"),
    }
}

pub(super) fn change_volume(volume: &str) {
    if !volume.is_empty() {
        let volume = volume.parse().ok();
        let Some(volume) = volume.filter(|&volume| volume <= sound::MAX_VOLUME) else {
            println!("the volume has to be from 0 to {}", sound::MAX_VOLUME);
            return;
        };
        if let Err(error) = sound::set_volume(volume) {
            println!("cannot play sound: {error}");
            return;
        }
    }
    match sound::volume() {
        Some(volume) => println!("the volume is {volume}"),
        None => println!("there is no sound card"),
    }
}

pub(super) fn system_information(system: &System) {
    let System {
        info,
        hardware,
        device,
    } = system;
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "optimized"
    };
    println!(
        "  kernel     unoKernel {}, {build}",
        env!("CARGO_PKG_VERSION")
    );
    match device {
        Some(device) if !device.product.is_empty() => {
            println!("  device     {} {}", device.manufacturer, device.product);
        }
        _ => println!("  device     unknown"),
    }
    println!("  processor  {}", cpu::name());
    println!(
        "  threads    {}, of which {} in use",
        hardware.processors.count,
        processors::count()
    );
    println!("  memory     {}", Memory::now());
    match info.framebuffer {
        Some(screen) => println!("  screen     {}x{}", screen.width, screen.height),
        None => println!("  screen     none"),
    }
    println!("  keyboards  {} on USB", usb::keyboards());
    let ps2_mouse = if ps2::has_mouse() { ", and PS/2" } else { "" };
    println!("  mice       {} on USB{ps2_mouse}", usb::mice());
    match sound::name() {
        Some(name) => println!("  sound      {name}"),
        None => println!("  sound      none"),
    }
    match network::own_address() {
        Ok(address) => println!("  network    {address}"),
        Err(error) => println!("  network    none, {error}"),
    }
    match unofs::space() {
        Ok((total, free)) => {
            println!(
                "  files      {} KiB used of {} KiB",
                (total - free) / 1024,
                total / 1024
            );
        }
        Err(error) => println!("  files      none, {error}"),
    }
    println!("  firmware   {}", info.firmware);
    println!("  uefi       {}", info.uefi_version);
    if let Some(time) = clock::time() {
        println!("  time       {time}");
    }
    let uptime = Uptime(cpu::timer::milliseconds() / 1000);
    println!("  uptime     {uptime}");
}

pub(super) struct Memory {
    pub(super) free: usize,
    pub(super) total: usize,
}

impl Memory {
    pub(super) fn now() -> Self {
        let frames = FRAMES.lock();
        Self {
            free: frames.free_frames(),
            total: frames.total_frames(),
        }
    }
}

impl fmt::Display for Memory {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let kib = |frames: usize| frames * FRAME_SIZE as usize / 1024;
        write!(
            f,
            "{} KiB used of {} MiB",
            kib(self.total - self.free),
            kib(self.total) / 1024
        )
    }
}

/// A number of seconds.
pub(super) struct Uptime(pub(super) u64);

impl fmt::Display for Uptime {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (days, hours, minutes, seconds) = (
            self.0 / 86400,
            self.0 / 3600 % 24,
            self.0 / 60 % 60,
            self.0 % 60,
        );
        if days > 0 {
            write!(f, "{days}d ")?;
        }
        write!(f, "{hours:02}:{minutes:02}:{seconds:02}")
    }
}

/// Where each name leads. The first one is used if there is no name.
pub(super) const LOCATIONS: [(&str, Location); 5] = [
    ("kernel", Location::Kernel),
    ("os", Location::Os),
    ("recovery", Location::Recovery),
    ("bootloader", Location::Settings),
    ("uefi", Location::Settings),
];

pub(super) fn find_location(name: &str) -> Option<Location> {
    LOCATIONS
        .iter()
        .find(|(known, _)| name.is_empty() || known.eq_ignore_ascii_case(name))
        .map(|&(_, location)| location)
}

pub(super) fn reboot(name: &str) {
    let Some(location) = find_location(name) else {
        println!("cannot restart to \"{name}\", only to kernel, os, recovery, bootloader or uefi");
        return;
    };
    match firmware::choose_next(location) {
        Ok(target) => {
            println!("restarting to {target}");
            firmware::restart();
            println!("the firmware did not restart the device");
        }
        Err(problem) => println!("cannot restart there: {problem}"),
    }
}

pub(super) fn power_off() {
    println!("turning off");
    firmware::power_off();
    println!("the firmware did not turn the device off");
}

//! Makes the page tables of the kernel, and starts to use them.

use super::{
    Access, AddressSpace, Caching, Existing, FIRMWARE_ROOT, KERNEL_SPACE, MapError, kernel_root,
};
use crate::boot::uefi::{BootInfo, Firmware, MemoryKind};
use crate::cpu::registers;
use crate::memory::frames::{FRAME_SIZE, FrameAllocator};
use core::arch::asm;
use core::ptr;
use core::sync::atomic::{AtomicU64, Ordering};

/// Builds the kernel's address space and switches to it. The firmware's page
/// tables are out of use afterwards.
///
/// # Safety
/// Must be called once, on the only running CPU, after `cpu::init`. `info` must
/// describe this machine.
pub unsafe fn init(info: &BootInfo, frames: &mut FrameAllocator) -> Result<(), MapError> {
    assert!(supports_no_execute(), "this CPU cannot protect data pages");
    let space = build(info, false, frames)?;
    let firmware_space = build(info, true, frames)?;

    *KERNEL_SPACE.lock() = Some(space);
    // SAFETY: everything the kernel uses is mapped where it was before.
    unsafe { use_here() };
    FIRMWARE_ROOT.store(firmware_space.root, Ordering::Relaxed);
    Ok(())
}

/// Maps the kernel, the screen and all memory. For the firmware, it adds what
/// that needs.
pub(super) fn build(
    info: &BootInfo,
    for_firmware: bool,
    frames: &mut FrameAllocator,
) -> Result<AddressSpace, MapError> {
    let mut space = AddressSpace::new(paging_levels(), frames)?;

    // The kernel's own sections go first, because the first mapping wins.
    for section in crate::cpu::image::sections() {
        // One page at a time, because a large page could not lose the part that
        // is the guard page of a stack.
        for page in (section.start..section.start + section.size).step_by(FRAME_SIZE as usize) {
            // SAFETY: nobody uses this address space yet.
            unsafe {
                space.map(
                    page,
                    page,
                    FRAME_SIZE,
                    section.access,
                    Caching::Normal,
                    frames,
                )?;
            }
        }
    }
    if let Some(screen) = info.framebuffer {
        let start = screen.base as u64;
        let first = start / FRAME_SIZE * FRAME_SIZE;
        let end = (start + screen.bytes() as u64).next_multiple_of(FRAME_SIZE);
        // SAFETY: as above.
        unsafe {
            space.map(
                first,
                first,
                end - first,
                Access::ReadWrite,
                Caching::WriteCombining,
                frames,
            )?;
        }
    }
    // Then everything else that is real memory. Page 0 stays out, so that using
    // a null pointer is always caught.
    for region in info.memory_map.regions() {
        let (access, caching) = match (region.kind, region.used_by) {
            _ if region.pages == 0 => continue,
            (MemoryKind::Unavailable, Firmware::Data) if for_firmware => {
                (Access::ReadWrite, Caching::Off)
            }
            (MemoryKind::Unavailable, _) => continue,
            (_, Firmware::Code) if for_firmware => (Access::Everything, Caching::Normal),
            _ => (Access::ReadWrite, Caching::Normal),
        };
        let size = region.pages.checked_mul(FRAME_SIZE);
        let end = size.and_then(|size| region.start.checked_add(size));
        let end = end.ok_or(MapError::OutOfRange)?;
        let start = region.start.max(FRAME_SIZE);
        if start < end {
            space.map_range(
                start,
                start,
                end - start,
                access,
                caching,
                Existing::Keep,
                frames,
            )?;
        }
    }
    for (_, guard) in crate::cpu::guard_pages() {
        // SAFETY: guard pages exist to never be used.
        unsafe { space.unmap(guard)? };
    }
    Ok(space)
}

pub(super) const EXTENDED_FEATURES: u32 = 0xC000_0080;

pub(super) const ENABLE_NO_EXECUTE: u64 = 1 << 11;

pub(super) const PAGE_ATTRIBUTES: u32 = 0x277;

/// The memory types that page table entries can choose from, one byte each. This
/// is the standard list, except that entry 4 is write combining.
pub(super) const MEMORY_TYPES: u64 = 0x0007_0401_0007_0406;

pub(super) const CR0_WRITE_PROTECT: u64 = 1 << 16;

pub(super) const CR4_GLOBAL_PAGES: u64 = 1 << 7;

pub(super) const CR4_FIVE_LEVELS: u64 = 1 << 12;

/// The settings that all processors get. The firmware of the first one picked
/// some of them, such as the number of levels.
pub(super) static CR0: AtomicU64 = AtomicU64::new(0);

pub(super) static CR4: AtomicU64 = AtomicU64::new(0);

pub(super) fn read_cr4() -> u64 {
    let cr4: u64;
    // SAFETY: reading CR4 has no side effects.
    unsafe { asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags)) };
    cr4
}

/// Switches to the kernel's address space.
///
/// # Safety
/// It must map everything in use at its current address. The first processor
/// must do this before any other one.
pub unsafe fn use_here() {
    if CR4.load(Ordering::Relaxed) == 0 {
        let cr0: u64;
        // SAFETY: reading CR0 has no side effects.
        unsafe { asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags)) };
        CR0.store(cr0 | CR0_WRITE_PROTECT, Ordering::Relaxed);
        CR4.store(read_cr4() & !CR4_GLOBAL_PAGES, Ordering::Relaxed);
    }
    // SAFETY: these settings only affect paging, and the caller promises that
    // the address space is complete.
    unsafe {
        registers::write(
            EXTENDED_FEATURES,
            registers::read(EXTENDED_FEATURES) | ENABLE_NO_EXECUTE,
        );
        registers::write(PAGE_ATTRIBUTES, MEMORY_TYPES);
        asm!(
            "mov cr3, {root}",
            // The CPU keeps pages marked global across that. Turning the
            // feature off makes it forget them too.
            "mov cr4, {cr4}",
            // Read-only pages do not bind the kernel without this.
            "mov cr0, {cr0}",
            // The screen changed its memory type, so empty the caches.
            "wbinvd",
            root = in(reg) kernel_root(),
            cr4 = in(reg) CR4.load(Ordering::Relaxed),
            cr0 = in(reg) CR0.load(Ordering::Relaxed),
            options(nostack, preserves_flags)
        );
    }
}

pub(super) fn paging_levels() -> u32 {
    if read_cr4() & CR4_FIVE_LEVELS != 0 {
        5
    } else {
        4
    }
}

/// What another processor needs in CR4 to turn on paging.
pub fn first_cr4() -> u32 {
    const PHYSICAL_ADDRESS_EXTENSION: u64 = 1 << 5;
    (PHYSICAL_ADDRESS_EXTENSION | read_cr4() & CR4_FIVE_LEVELS) as u32
}

/// Prepares two pages below 4 GiB for other processors to start in. The one at
/// `code` can run code from then on, and the one at `root` becomes the top table
/// of an address space that has all of the kernel.
///
/// # Safety
/// `init` must have run, and nothing else may use the pages.
pub unsafe fn prepare_start(
    code: u64,
    root: u64,
    frames: &mut FrameAllocator,
) -> Result<(), MapError> {
    // The kernel's own address space never has code that could be changed, not
    // even for this. The one of the firmware is different anyway.
    let mut space = AddressSpace {
        root: FIRMWARE_ROOT.load(Ordering::Relaxed),
        levels: paging_levels(),
        own_pages: 0,
    };
    // SAFETY: only the firmware uses that address space, and it is not running.
    // The page for the table is free.
    unsafe {
        space.unmap(code)?;
        space.map(
            code,
            code,
            FRAME_SIZE,
            Access::Execute,
            Caching::Normal,
            frames,
        )?;
        ptr::copy_nonoverlapping(space.root as *const u64, root as *mut u64, 512);
    }
    Ok(())
}

pub(super) fn supports_no_execute() -> bool {
    use core::arch::x86_64::__cpuid;
    __cpuid(0x8000_0000).eax >= 0x8000_0001 && __cpuid(0x8000_0001).edx & 1 << 20 != 0
}

//! Checks that pages do what they should.

use super::{Access, AddressSpace, Caching, HALF, KERNEL_SPACE, MapError, Mapping, PROGRAMS};
use crate::boot::uefi::{BootInfo, MemoryKind};
use crate::memory::frames::{FRAME_SIZE, FrameAllocator};

pub fn self_test(info: &BootInfo, frames: &mut FrameAllocator) {
    use crate::cpu::exceptions::{can_execute, can_read, can_write};
    use crate::util::sync::BootCell;

    static CONSTANT: u64 = 5;
    /// The machine code for "return", in memory that is not for code.
    static DATA: BootCell<[u8; 16]> = BootCell::new([0xC3; 16]);

    let code = self_test as *const () as u64;
    let constant = &raw const CONSTANT as u64;
    let data = DATA.as_ptr() as u64;
    assert_eq!(
        (
            can_read(code),
            can_write(code),
            can_execute(code_that_returns())
        ),
        (true, false, true),
        "code"
    );
    assert_eq!(
        (can_read(constant), can_write(constant)),
        (true, false),
        "constants"
    );
    assert_eq!(
        (can_read(data), can_write(data), can_execute(data)),
        (true, true, false),
        "data"
    );
    assert!(!can_read(0), "null must not be readable");
    for (name, guard) in crate::cpu::guard_pages() {
        assert!(!can_read(guard + FRAME_SIZE - 1), "{name} guard page");
        assert!(can_read(guard + FRAME_SIZE), "{name}");
    }

    let mut space = KERNEL_SPACE.lock();
    let space = space.as_mut().expect("paging is set up");
    for region in info.memory_map.regions().filter(|r| r.pages > 0) {
        let last = region.start + (region.pages - 1) * FRAME_SIZE;
        for address in [region.start.max(FRAME_SIZE), last] {
            if matches!(region.kind, MemoryKind::Free | MemoryKind::Reclaimable) && address != 0 {
                let expected = Mapping {
                    physical: address,
                    access: Access::ReadWrite,
                    caching: Caching::Normal,
                };
                assert_eq!(space.look_up(address), Some(expected));
            }
        }
    }
    if let Some(screen) = info.framebuffer {
        let last = screen.base as u64 + screen.bytes() as u64 - 1;
        for address in [screen.base as u64, last] {
            let mapping = space.look_up(address).expect("the screen is mapped");
            assert_eq!(mapping.physical, address);
            assert_eq!(mapping.caching, Caching::WriteCombining);
        }
    }
    test_mapping(space, frames);
}

/// The address of a lone return instruction.
pub(super) fn code_that_returns() -> u64 {
    #[unsafe(naked)]
    extern "sysv64" fn nothing() {
        core::arch::naked_asm!("ret")
    }
    nothing as *const () as u64
}

pub(super) fn test_mapping(space: &mut AddressSpace, frames: &mut FrameAllocator) {
    use crate::cpu::exceptions::{can_execute, can_read, can_write};
    // The start of the upper half, which the kernel does not use yet.
    const START: u64 = HALF.wrapping_neg();

    let first = frames.allocate().expect("a frame is free");
    let second = frames.allocate().expect("a frame is free");
    let mut map = |space: &mut AddressSpace, start, physical, size, access| {
        // SAFETY: the test owns these frames, and only uses raw pointers.
        unsafe { space.map(start, physical, size, access, Caching::Normal, frames) }
    };
    let page = FRAME_SIZE;

    assert!(!can_read(START));
    assert_eq!(
        map(space, START, first.address(), page, Access::ReadWrite),
        Ok(())
    );
    // Both addresses have to lead to the same memory.
    // SAFETY: the frame is ours and mapped twice.
    unsafe {
        (first.address() as *mut u64).write_volatile(0x1234);
        assert_eq!((START as *const u64).read_volatile(), 0x1234);
        (START as *mut u64).write_volatile(0x5678);
        assert_eq!((first.address() as *const u64).read_volatile(), 0x5678);
    }
    assert!(!can_execute(START));
    assert_eq!(
        map(space, START, second.address(), page, Access::ReadWrite),
        Err(MapError::AlreadyMapped)
    );
    assert_eq!(
        map(
            space,
            START + page,
            second.address(),
            page,
            Access::ReadOnly
        ),
        Ok(())
    );
    assert!(can_read(START + page) && !can_write(START + page));

    for (start, physical, size, error) in [
        (START + 1, 0, page, MapError::Misaligned),
        (START, 0, page + 8, MapError::Misaligned),
        (HALF, 0, page, MapError::OutOfRange),
        (HALF - page, 0, 2 * page, MapError::OutOfRange),
        (START - page, 0, 2 * page, MapError::OutOfRange),
        (0u64.wrapping_sub(page), 0, 2 * page, MapError::OutOfRange),
        (START, 1 << 52, page, MapError::OutOfRange),
        (PROGRAMS.start, 0, page, MapError::OutOfRange),
        (PROGRAMS.end - page, 0, page, MapError::OutOfRange),
    ] {
        let result = map(space, start, physical, size, Access::ReadOnly);
        assert_eq!(result, Err(error), "mapping {start:#x}");
    }

    // The CPU has used these pages, so this also checks that it forgets them.
    // SAFETY: the test is done with them.
    unsafe {
        assert_eq!(space.unmap(START), Ok(first.address()));
        assert_eq!(space.unmap(START + page), Ok(second.address()));
        assert_eq!(space.unmap(START), Err(MapError::NotMapped));
    }
    assert!(!can_read(START) && !can_read(START + page));
    frames.free(first);
    frames.free(second);
}

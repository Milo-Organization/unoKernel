//! x86 I/O ports.

use core::arch::asm;

/// # Safety
/// Writing to a port can make hardware do anything.
pub unsafe fn write_u8(port: u16, value: u8) {
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags))
    };
}

/// # Safety
/// Writing to a port can make hardware do anything.
pub unsafe fn write_u16(port: u16, value: u16) {
    unsafe {
        asm!("out dx, ax", in("dx") port, in("ax") value, options(nomem, nostack, preserves_flags))
    };
}

/// # Safety
/// Writing to a port can make hardware do anything.
pub unsafe fn write_u32(port: u16, value: u32) {
    unsafe {
        asm!("out dx, eax", in("dx") port, in("eax") value, options(nomem, nostack, preserves_flags))
    };
}

/// # Safety
/// Reading some ports changes the state of the hardware.
pub unsafe fn read_u8(port: u16) -> u8 {
    let value;
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags))
    };
    value
}

/// # Safety
/// Reading some ports changes the state of the hardware.
pub unsafe fn read_u16(port: u16) -> u16 {
    let value;
    unsafe {
        asm!("in ax, dx", in("dx") port, out("ax") value, options(nomem, nostack, preserves_flags))
    };
    value
}

/// # Safety
/// Reading some ports changes the state of the hardware.
pub unsafe fn read_u32(port: u16) -> u32 {
    let value;
    unsafe {
        asm!("in eax, dx", in("dx") port, out("eax") value, options(nomem, nostack, preserves_flags))
    };
    value
}

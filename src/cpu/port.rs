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
/// Reading some ports changes the state of the hardware.
pub unsafe fn read_u8(port: u16) -> u8 {
    let value;
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags))
    };
    value
}

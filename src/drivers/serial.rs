//! Text output on the first serial port (COM1), at 115200 baud.

use crate::cpu::context;
use crate::cpu::port::{read_u8, write_u8};
use core::fmt;
use core::sync::atomic::{AtomicBool, Ordering};

const COM1: u16 = 0x3F8;
const LINE_STATUS: u16 = COM1 + 5;
const DATA_READY: u8 = 1 << 0;
const TRANSMIT_READY: u8 = 1 << 5;
const TRANSMIT_DONE: u8 = 1 << 6;

static PRESENT: AtomicBool = AtomicBool::new(false);

/// Sets the port up, and leaves it disabled if no working port answers.
pub fn init() {
    // Let the firmware's last byte leave before changing the settings.
    wait_for(TRANSMIT_DONE);
    // The firmware still runs, and looks for input on this port from time to time.
    // It could take the byte that comes back below, so it has to wait.
    // SAFETY: these are the standard COM1 registers, which nothing else uses in
    // the meantime.
    let present = context::without_interrupts(|| unsafe {
        write_u8(COM1 + 1, 0x00); // no interrupts
        write_u8(COM1 + 3, 0x80); // select the baud rate divisor
        write_u8(COM1, 0x01); // divisor 1: 115200 baud
        write_u8(COM1 + 1, 0x00);
        write_u8(COM1 + 3, 0x03); // 8 data bits, no parity, 1 stop bit
        write_u8(COM1 + 2, 0xC7); // turn on and clear the FIFOs
        write_u8(COM1 + 4, 0x1E); // loopback mode: what we send comes back
        write_u8(COM1, 0xAE);
        // Real hardware needs about 90 microseconds to pass the byte around.
        let answered = wait_for(DATA_READY) && read_u8(COM1) == 0xAE;
        write_u8(COM1 + 4, 0x0F); // normal mode
        answered
    });
    PRESENT.store(present, Ordering::Relaxed);
}

/// Waits for a line status bit. Gives up after roughly a tenth of a second, so
/// a missing or stuck port cannot hang the kernel.
fn wait_for(bit: u8) -> bool {
    for _ in 0..100_000 {
        // SAFETY: reading the line status has no side effect we rely on.
        if unsafe { read_u8(LINE_STATUS) } & bit != 0 {
            return true;
        }
        core::hint::spin_loop();
    }
    false
}

fn send(byte: u8) {
    wait_for(TRANSMIT_READY);
    // SAFETY: COM1 was set up by `init`.
    unsafe { write_u8(COM1, byte) };
}

/// Writes to COM1. It takes no lock, so fault handlers can always use it.
pub struct Serial;

impl fmt::Write for Serial {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if PRESENT.load(Ordering::Relaxed) {
            for byte in text.bytes() {
                match byte {
                    b'\n' => send(b'\r'),
                    // Going back does not erase anything by itself.
                    0x08 => [0x08, b' '].into_iter().for_each(send),
                    _ => {}
                }
                send(byte);
            }
        }
        Ok(())
    }
}

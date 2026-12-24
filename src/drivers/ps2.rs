//! PS/2 keyboards and mice. Laptops still have them on the inside, where the
//! touchpad often looks like a mouse.
//!
//! The interrupt handler only stores the bytes it gets. What they mean gets
//! worked out later, outside of the handler.

use crate::cpu::{port, timer};
use crate::input::mouse::{self, Motion};
use crate::util::sync::SpinLock;
use crate::{input::keyboard, process::task};
use core::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering};

const DATA: u16 = 0x60;
/// The state of the controller when read, commands when written.
const CONTROL: u16 = 0x64;

const HAS_DATA: u8 = 1 << 0;
const IS_BUSY: u8 = 1 << 1;
const FROM_MOUSE: u8 = 1 << 5;

const ACKNOWLEDGED: u8 = 0xFA;

const QUEUE_SIZE: usize = 256;
/// Marks bytes from the mouse in the queue.
const MOUSE_BYTE: u16 = 1 << 8;

/// Bytes on their way from the interrupt handler to `poll`. Only the handler
/// moves `END`, and only `poll` moves `START`, so no lock is needed.
static QUEUE: [AtomicU16; QUEUE_SIZE] = [const { AtomicU16::new(0) }; QUEUE_SIZE];
static START: AtomicUsize = AtomicUsize::new(0);
static END: AtomicUsize = AtomicUsize::new(0);

static MOUSE: SpinLock<MouseDecoder> = SpinLock::new(MouseDecoder::new(false));
static HAS_MOUSE: AtomicBool = AtomicBool::new(false);

pub fn has_mouse() -> bool {
    HAS_MOUSE.load(Ordering::Relaxed)
}

fn status() -> u8 {
    // SAFETY: reading the state has no side effects.
    unsafe { port::read_u8(CONTROL) }
}

/// Called by the interrupt handler, for both devices.
pub fn on_interrupt() {
    let status = status();
    if status & HAS_DATA == 0 {
        return;
    }
    // SAFETY: this takes the waiting byte, which makes room for the next one.
    let byte = u16::from(unsafe { port::read_u8(DATA) });
    let end = END.load(Ordering::Relaxed);
    if end - START.load(Ordering::Acquire) < QUEUE_SIZE {
        let source = if status & FROM_MOUSE != 0 {
            MOUSE_BYTE
        } else {
            0
        };
        QUEUE[end % QUEUE_SIZE].store(byte | source, Ordering::Relaxed);
        END.store(end + 1, Ordering::Release);
        task::notify();
    }
}

fn has_bytes() -> bool {
    START.load(Ordering::Relaxed) != END.load(Ordering::Acquire)
}

/// Handles everything that came in.
fn poll() {
    while has_bytes() {
        let start = START.load(Ordering::Relaxed);
        let byte = QUEUE[start % QUEUE_SIZE].load(Ordering::Relaxed);
        START.store(start + 1, Ordering::Release);
        if byte & MOUSE_BYTE == 0 {
            keyboard::handle_code(byte as u8);
        } else {
            let report = MOUSE.lock().decode(byte as u8, timer::milliseconds());
            if let Some((motion, wheel, buttons)) = report {
                mouse::handle(motion, wheel, buttons);
            }
        }
    }
}

/// The task that handles the bytes. It also notices the keys that stop a
/// program, which has to work when nothing asks for a key.
pub extern "sysv64" fn run() -> ! {
    loop {
        poll();
        task::wait_for(None, has_bytes);
    }
}

/// Puts the bytes from a mouse together. It sends three for each movement, or
/// four if it has a wheel.
struct MouseDecoder {
    has_wheel: bool,
    bytes: [u8; 4],
    count: usize,
    last_time: u64,
}

impl MouseDecoder {
    const fn new(has_wheel: bool) -> Self {
        Self {
            has_wheel,
            bytes: [0; 4],
            count: 0,
            last_time: 0,
        }
    }

    /// Returns the motion, how far the wheel turned, and the buttons.
    fn decode(&mut self, byte: u8, now: u64) -> Option<(Motion, i32, u8)> {
        const IS_FIRST: u8 = 1 << 3;
        const LEFT: u8 = 1 << 4;
        const DOWN: u8 = 1 << 5;
        const TOO_FAR: u8 = 0b1100_0000;
        /// The bytes of one movement come right after each other, so after a
        /// longer break some must have got lost.
        const LONGEST_BREAK: u64 = 200;

        if now > self.last_time + LONGEST_BREAK {
            self.count = 0;
        }
        self.last_time = now;
        if self.count == 0 && byte & IS_FIRST == 0 {
            return None;
        }
        self.bytes[self.count] = byte;
        self.count += 1;
        if self.count < 3 + usize::from(self.has_wheel) {
            return None;
        }
        self.count = 0;

        let [first, x, y, wheel] = self.bytes;
        let extend = |byte: u8, sign: u8| i32::from(byte) - i32::from(first & sign != 0) * 256;
        // The Y axis points up, and the wheel's towards the person.
        let motion = if first & TOO_FAR == 0 {
            Motion::By(extend(x, LEFT), -extend(y, DOWN))
        } else {
            Motion::By(0, 0)
        };
        let wheel = if self.has_wheel {
            -(i32::from((wheel << 4) as i8) >> 4)
        } else {
            0
        };
        Some((motion, wheel, first & 0b111))
    }
}

/// Waits until the state has the given bits. Gives up after roughly a tenth of a
/// second, so missing hardware cannot hang the kernel.
fn wait_for(bits: u8, value: u8) -> Result<(), &'static str> {
    for _ in 0..100_000 {
        if status() & bits == value {
            return Ok(());
        }
        core::hint::spin_loop();
    }
    Err("the PS/2 controller does not answer")
}

/// # Safety
/// The byte must be a valid command or its data.
unsafe fn send(port: u16, byte: u8) -> Result<(), &'static str> {
    wait_for(IS_BUSY, 0)?;
    unsafe { port::write_u8(port, byte) };
    Ok(())
}

fn receive() -> Result<u8, &'static str> {
    wait_for(HAS_DATA, HAS_DATA)?;
    // SAFETY: a byte is waiting for us.
    Ok(unsafe { port::read_u8(DATA) })
}

/// Throws away everything that is waiting. The controller only sends an
/// interrupt for a new byte once the last one has been read.
fn discard_input() {
    for _ in 0..32 {
        if status() & HAS_DATA == 0 {
            break;
        }
        // SAFETY: a byte is waiting, and nobody wants it.
        unsafe { port::read_u8(DATA) };
    }
}

/// Waits for a device to agree. Other bytes can come in before that.
fn wait_for_answer() -> Result<(), &'static str> {
    let mut answers = (0..16).map_while(|_| receive().ok());
    if answers.any(|answer| answer == ACKNOWLEDGED) {
        Ok(())
    } else {
        Err("it does not answer")
    }
}

/// # Safety
/// The byte must be a valid command for a mouse, or its data.
unsafe fn tell_mouse(byte: u8) -> Result<(), &'static str> {
    const TO_MOUSE: u8 = 0xD4;
    unsafe {
        send(CONTROL, TO_MOUSE)?;
        send(DATA, byte)?;
    }
    wait_for_answer()
}

/// What was found. Without a controller there is neither.
pub struct Devices {
    pub keyboard: Result<(), &'static str>,
    pub mouse: Result<(), &'static str>,
}

/// Finds the keyboard and the mouse, and tells them to report what happens.
///
/// # Safety
/// Must be called once, with interrupts off, and with the interrupts of both
/// connected already.
pub unsafe fn init() -> Devices {
    const NOTHING: &str = "there is no PS/2 controller";
    const KEYBOARD_ON: u8 = 0xAE;

    // Ports without a device read as all ones.
    if status() == 0xFF {
        return Devices {
            keyboard: Err(NOTHING),
            mouse: Err(NOTHING),
        };
    }
    // SAFETY: these are the controller's standard commands, and the caller
    // promises that nothing else is using it.
    unsafe {
        if let Err(problem) = set_up_controller() {
            return Devices {
                keyboard: Err(problem),
                mouse: Err(problem),
            };
        }
        // Only one of them may talk at a time while they get their settings.
        let mouse = start_mouse();
        discard_input();
        let keyboard = send(CONTROL, KEYBOARD_ON).and_then(|()| start_keyboard());
        HAS_MOUSE.store(mouse.is_ok(), Ordering::Relaxed);
        discard_input();
        Devices { keyboard, mouse }
    }
}

/// # Safety
/// The same as for `init`.
unsafe fn set_up_controller() -> Result<(), &'static str> {
    unsafe {
        send(CONTROL, 0xAD)?; // keyboard off
        send(CONTROL, 0xA7)?; // mouse off
        discard_input();

        send(CONTROL, 0x20)?; // read the settings
        let mut settings = receive()?;
        settings |= 0b11; // interrupts for both
        settings |= 1 << 4; // the keyboard stays off for now
        settings &= !(1 << 5); // mouse on
        settings |= 1 << 6; // translate to the codes that `keyboard` knows
        send(CONTROL, 0x60)?; // write the settings
        send(DATA, settings)
    }
}

/// # Safety
/// The same as for `init`. The keyboard has to be off.
unsafe fn start_mouse() -> Result<(), &'static str> {
    const STANDARD_SETTINGS: u8 = 0xF6;
    const SET_RATE: u8 = 0xF3;
    const GET_KIND: u8 = 0xF2;
    const START: u8 = 0xF4;
    const WITH_WHEEL: u8 = 3;

    unsafe {
        tell_mouse(STANDARD_SETTINGS).map_err(|_| "no mouse is connected")?;
        // These rates in a row turn the wheel on, for mice that have one.
        for rate in [200, 100, 80] {
            tell_mouse(SET_RATE)?;
            tell_mouse(rate)?;
        }
        tell_mouse(GET_KIND)?;
        let has_wheel = receive()? == WITH_WHEEL;
        tell_mouse(SET_RATE)?;
        tell_mouse(100)?;
        *MOUSE.lock() = MouseDecoder::new(has_wheel);
        tell_mouse(START)
    }
}

/// # Safety
/// The same as for `init`.
unsafe fn start_keyboard() -> Result<(), &'static str> {
    // Standard settings, then start sending keys.
    for command in [0xF6, 0xF4] {
        unsafe { send(DATA, command)? };
        wait_for_answer().map_err(|_| "no keyboard is connected")?;
    }
    Ok(())
}

/// Sends bytes through the real controller, which arrive as if someone had used
/// the devices. Interrupts and the timer must be on.
pub fn self_test() {
    use keyboard::Key;
    const AS_KEYBOARD: u8 = 0xD2;
    const AS_MOUSE: u8 = 0xD3;

    let pretend = |command: u8, byte: u8| {
        // SAFETY: these commands make the next byte look like it came from one
        // of the devices.
        unsafe {
            send(CONTROL, command).expect("the controller answers");
            send(DATA, byte).expect("the controller answers");
        }
        // The handler can run on another processor, which may be asleep.
        let is_taken = timer::wait_until(1_000_000, || status() & HAS_DATA == 0);
        assert!(is_taken, "the interrupt handler takes the byte");
    };

    // More than the queue holds, to see it wrap around.
    for round in 0..80 {
        for code in [0x2A, 0x23, 0xAA, 0x17] {
            pretend(AS_KEYBOARD, code);
        }
        poll();
        for expected in ['H', 'i'] {
            let key = keyboard::take_key();
            assert_eq!(key, Some(Key::Character(expected)), "round {round}");
        }
        assert_eq!(keyboard::take_key(), None);
    }

    assert!(has_mouse() && MOUSE.lock().has_wheel);
    let before = mouse::state();
    for byte in [0b0010_1001, 5, 0xFD, 0x01, 0b0000_1000, 0, 0, 0x0F] {
        pretend(AS_MOUSE, byte);
    }
    poll();
    let after = mouse::state();
    assert_eq!((after.x, after.y), (before.x + 5, before.y + 3));
    assert_eq!(after.buttons, 0);
    assert_eq!(after.presses, before.presses.wrapping_add(1));
    assert_eq!(after.wheel, before.wheel);

    let mut decoder = MouseDecoder::new(false);
    // A byte that cannot be the first one, then a movement to the left.
    let bytes = [0x00, 0x18, 0xFF, 0x01];
    let mut reports = bytes.iter().filter_map(|&byte| decoder.decode(byte, 0));
    assert_eq!(reports.next(), Some((Motion::By(-1, -1), 0, 0)));
    assert_eq!(reports.next(), None);
    // The rest of this one got lost.
    assert_eq!(decoder.decode(0x08, 0), None);
    let bytes = [0x09, 1, 0];
    let mut reports = bytes.iter().filter_map(|&byte| decoder.decode(byte, 500));
    assert_eq!(reports.next(), Some((Motion::By(1, 0), 0, 1)));
}

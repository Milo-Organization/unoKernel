//! Keys from every keyboard, and the driver for the PS/2 one, which laptops
//! still have on the inside. Its interrupt handler only stores the codes it gets.
//! Turning them into keys happens later, outside of the handler.

use crate::cpu::{port, timer};
use crate::sync::SpinLock;
use crate::{log, task};
use core::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

const DATA: u16 = 0x60;
/// The state of the keyboard controller when read, commands when written.
const CONTROL: u16 = 0x64;

const HAS_DATA: u8 = 1 << 0;
const IS_BUSY: u8 = 1 << 1;
const FROM_MOUSE: u8 = 1 << 5;

const ACKNOWLEDGED: u8 = 0xFA;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Character(char),
    Enter,
    Backspace,
    /// Control and C, which stops a program.
    Stop,
}

impl Key {
    /// What programs get for it.
    pub fn character(self) -> char {
        match self {
            Self::Character(character) => character,
            Self::Enter => '\n',
            Self::Backspace => '\u{8}',
            Self::Stop => '\u{3}',
        }
    }
}

const QUEUE_SIZE: usize = 128;

/// Codes on their way from the interrupt handler to `poll`. Only the handler
/// moves `END`, and only `poll` moves `START`, so no lock is needed.
static QUEUE: [AtomicU8; QUEUE_SIZE] = [const { AtomicU8::new(0) }; QUEUE_SIZE];
static START: AtomicUsize = AtomicUsize::new(0);
static END: AtomicUsize = AtomicUsize::new(0);

static DECODER: SpinLock<Decoder> = SpinLock::new(Decoder::new());

fn status() -> u8 {
    // SAFETY: reading the state has no side effects.
    unsafe { port::read_u8(CONTROL) }
}

/// Called by the interrupt handler.
pub fn on_interrupt() {
    let status = status();
    if status & HAS_DATA == 0 {
        return;
    }
    // SAFETY: this takes the waiting byte, which makes room for the next one.
    let code = unsafe { port::read_u8(DATA) };
    let end = END.load(Ordering::Relaxed);
    let is_full = end - START.load(Ordering::Acquire) == QUEUE_SIZE;
    if status & FROM_MOUSE == 0 && !is_full {
        QUEUE[end % QUEUE_SIZE].store(code, Ordering::Relaxed);
        END.store(end + 1, Ordering::Release);
        task::notify();
    }
}

/// Are there codes for `poll`?
pub fn has_codes() -> bool {
    START.load(Ordering::Relaxed) != END.load(Ordering::Acquire)
}

/// Handles the codes that came in from the PS/2 keyboard.
pub fn poll() {
    while has_codes() {
        let start = START.load(Ordering::Relaxed);
        let code = QUEUE[start % QUEUE_SIZE].load(Ordering::Relaxed);
        START.store(start + 1, Ordering::Release);
        handle_code(code);
    }
}

/// The task that turns codes into keys. It also notices the keys that stop a
/// program, which has to work when nothing asks for a key.
pub extern "sysv64" fn run() -> ! {
    loop {
        poll();
        task::wait_for(None, has_codes);
    }
}

/// Handles a code, from any keyboard.
pub fn handle_code(code: u8) {
    match DECODER.lock().decode(code) {
        Some(Key::Stop) => task::stop_focused(),
        Some(key) => {
            KEYS.lock().push(key);
            task::notify();
        }
        None => {}
    }
}

/// Keys that nobody has asked for yet.
struct KeyQueue {
    keys: [Key; QUEUE_SIZE],
    start: usize,
    length: usize,
}

static KEYS: SpinLock<KeyQueue> = SpinLock::new(KeyQueue {
    keys: [Key::Enter; QUEUE_SIZE],
    start: 0,
    length: 0,
});

impl KeyQueue {
    /// Ignores the key if there are too many, like a PC that beeps.
    fn push(&mut self, key: Key) {
        if self.length < QUEUE_SIZE {
            self.keys[(self.start + self.length) % QUEUE_SIZE] = key;
            self.length += 1;
        }
    }

    fn pop(&mut self) -> Option<Key> {
        self.length = self.length.checked_sub(1)?;
        let key = self.keys[self.start];
        self.start = (self.start + 1) % QUEUE_SIZE;
        Some(key)
    }
}

/// Waits for a key, and shows where it will go. Only the task that has the
/// keyboard gets any. Returns nothing at the time `until`, or when the task
/// should stop.
pub fn read_key(until: Option<u64>) -> Option<Key> {
    /// The mark is there for half of the time.
    const BLINK: u64 = 500;
    loop {
        let now = timer::milliseconds();
        if task::has_focus() {
            log::show_cursor((now / BLINK).is_multiple_of(2));
        }
        let next_change = (now / BLINK + 1) * BLINK;
        let mut key = None;
        task::wait_for(Some(until.unwrap_or(u64::MAX).min(next_change)), || {
            if task::has_focus() {
                key = KEYS.lock().pop();
            }
            key.is_some()
        });
        let is_late = until.is_some_and(|until| timer::milliseconds() >= until);
        if key.is_some() || is_late || task::is_stopping() {
            return key;
        }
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
    Err("the keyboard controller does not answer")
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

/// Finds the keyboard and tells it to send keys.
///
/// # Safety
/// Must be called once, with interrupts off, and with the keyboard's interrupt
/// connected already.
pub unsafe fn init() -> Result<(), &'static str> {
    // Ports without a device read as all ones.
    if status() == 0xFF {
        return Err("there is no PS/2 keyboard controller");
    }
    // SAFETY: these are the controller's standard commands, and the caller
    // promises that nothing else is using it.
    unsafe {
        send(CONTROL, 0xAD)?; // keyboard off
        send(CONTROL, 0xA7)?; // mouse off
        discard_input();

        send(CONTROL, 0x20)?; // read the settings
        let mut settings = receive()?;
        settings |= 1 << 0; // interrupts for the keyboard
        settings &= !(1 << 1); // but not for the mouse
        settings &= !(1 << 4); // keyboard on
        settings |= 1 << 6; // translate to the codes that `Decoder` knows
        send(CONTROL, 0x60)?; // write the settings
        send(DATA, settings)?;
        send(CONTROL, 0xAE)?; // keyboard on

        // Standard settings, then start sending keys.
        for command in [0xF6, 0xF4] {
            send(DATA, command)?;
            // Keys pressed earlier can come in before the answer.
            let mut answers = (0..16).map(|_| receive());
            if !answers.any(|answer| answer == Ok(ACKNOWLEDGED)) {
                return Err("no keyboard is connected");
            }
        }
    }
    discard_input();
    Ok(())
}

/// Turns codes into keys, for the US layout.
struct Decoder {
    left_shift: bool,
    right_shift: bool,
    control: bool,
    alt: bool,
    caps_lock: bool,
    /// Holding Caps Lock down repeats its code, which must not switch it again.
    caps_lock_held: bool,
    /// The last code was a prefix, which gives the next one another meaning.
    extended: bool,
    /// Codes to ignore. Pause sends a long sequence of its own.
    skip: u8,
}

/// What each code types, without and with Shift. Zero stands for keys that do
/// not type anything.
const PLAIN: &[u8; 58] =
    b"\0\x001234567890-=\x08\0qwertyuiop[]\n\0asdfghjkl;'`\0\\zxcvbnm,./\0*\0 ";
const SHIFTED: &[u8; 58] =
    b"\0\0!@#$%^&*()_+\x08\0QWERTYUIOP{}\n\0ASDFGHJKL:\"~\0|ZXCVBNM<>?\0*\0 ";
/// The number pad, starting at code 0x47. It always types numbers.
const NUMBER_PAD: &[u8; 13] = b"789-456+1230.";

const RELEASED: u8 = 0x80;

impl Decoder {
    const fn new() -> Self {
        Self {
            left_shift: false,
            right_shift: false,
            control: false,
            alt: false,
            caps_lock: false,
            caps_lock_held: false,
            extended: false,
            skip: 0,
        }
    }

    fn decode(&mut self, code: u8) -> Option<Key> {
        if self.skip > 0 {
            self.skip -= 1;
            return None;
        }
        match code {
            0xE0 => {
                self.extended = true;
                return None;
            }
            0xE1 => {
                self.skip = 2;
                return None;
            }
            _ => {}
        }
        let extended = core::mem::take(&mut self.extended);
        let pressed = code & RELEASED == 0;
        let code = code & !RELEASED;
        match (extended, code) {
            (false, 0x2A) => self.left_shift = pressed,
            (false, 0x36) => self.right_shift = pressed,
            (_, 0x1D) => self.control = pressed,
            (_, 0x38) => self.alt = pressed,
            (false, 0x3A) => {
                if pressed && !self.caps_lock_held {
                    self.caps_lock = !self.caps_lock;
                }
                self.caps_lock_held = pressed;
            }
            (false, 0x2E) if pressed && self.control => return Some(Key::Stop),
            _ if pressed && !self.control && !self.alt => return self.key(extended, code),
            _ => {}
        }
        None
    }

    fn key(&self, extended: bool, code: u8) -> Option<Key> {
        let shift = self.left_shift || self.right_shift;
        let index = usize::from(code);
        let character = match (extended, code) {
            // These exist twice, with a prefix for the one on the number pad.
            (true, 0x1C) => b'\n',
            (true, 0x35) => b'/',
            (true, _) => return None,
            (false, 0x47..=0x53) => NUMBER_PAD[index - 0x47],
            _ => {
                let plain = *PLAIN.get(index)?;
                if shift != (self.caps_lock && plain.is_ascii_alphabetic()) {
                    SHIFTED[index]
                } else {
                    plain
                }
            }
        };
        match character {
            0 => None,
            b'\n' => Some(Key::Enter),
            0x08 => Some(Key::Backspace),
            character => Some(Key::Character(character.into())),
        }
    }
}

/// Checks the decoder, then sends codes through the real controller, which
/// arrive as if someone had typed them. Interrupts and the timer must be on.
pub fn self_test() {
    let types = |codes: &[u8], expected: &str| {
        let mut decoder = Decoder::new();
        let mut keys = codes.iter().filter_map(|&code| decoder.decode(code));
        for character in expected.chars() {
            let key = match character {
                '\n' => Key::Enter,
                '\u{8}' => Key::Backspace,
                character => Key::Character(character),
            };
            assert_eq!(keys.next(), Some(key), "in {expected:?}");
        }
        assert_eq!(keys.next(), None, "after {expected:?}");
    };
    types(&[0x1E, 0x9E, 0x02, 0x39, 0x1C, 0x0E], "a1 \n\u{8}");
    // Either Shift, and both at once.
    types(&[0x2A, 0x1E, 0x02, 0x36, 0xAA, 0x1E, 0xB6, 0x1E], "A!Aa");
    // Caps Lock, held down for a while, only affects letters.
    types(&[0x3A, 0x3A, 0xBA, 0x1E, 0x02, 0x2A, 0x1E, 0x02], "A1a!");
    types(&[0x3A, 0xBA, 0x3A, 0xBA, 0x1E], "a");
    // Control and Alt type nothing, and neither do arrow keys.
    types(&[0x1D, 0x1E, 0x9D, 0xE0, 0x38, 0x1E, 0xE0, 0xB8, 0x1E], "a");
    types(
        &[0xE0, 0x48, 0xE0, 0xC8, 0x48, 0xE0, 0x35, 0xE0, 0x1C],
        "8/\n",
    );
    // Pause must not leave Control pressed.
    types(&[0xE1, 0x1D, 0x45, 0xE1, 0x9D, 0xC5, 0x1E], "a");
    types(&[0x32, 0x2C, 0x35, 0x28, 0x29, 0x2B, 0x7F], "mz/'`\\");
    let mut decoder = Decoder::new();
    assert_eq!(decoder.decode(0x1D), None);
    assert_eq!(decoder.decode(0x2E), Some(Key::Stop));
    let next_key = || KEYS.lock().pop();

    // More than the queue holds, to see it wrap around.
    for round in 0..50 {
        for code in [0x2A, 0x23, 0xAA, 0x17] {
            // SAFETY: this command makes the next byte look like a key.
            unsafe {
                send(CONTROL, 0xD2).expect("the controller answers");
                send(DATA, code).expect("the controller answers");
            }
            wait_for(HAS_DATA, 0).expect("the interrupt handler takes the code");
        }
        poll();
        for expected in ['H', 'i'] {
            assert_eq!(next_key(), Some(Key::Character(expected)), "round {round}");
        }
        assert_eq!(next_key(), None);
    }
}

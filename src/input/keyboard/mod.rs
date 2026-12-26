//! Keys from every keyboard. All drivers send the codes that PS/2 keyboards use,
//! and this turns them into characters.

mod test;

pub use test::self_test;

use super::layouts::{self, Choice};
use crate::abi::{Error, KeyEvent};
use crate::boot::firmware;
use crate::cpu::timer;
use crate::power::rest;
use crate::util::sync::SpinLock;
use crate::{console::log, process::task};
use core::sync::atomic::{AtomicU64, Ordering};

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

const QUEUE_SIZE: usize = 256;

static DECODER: SpinLock<Decoder> = SpinLock::new(Decoder::new());
/// When someone typed for the last time, in milliseconds.
static TYPED: AtomicU64 = AtomicU64::new(0);

pub fn typed_at() -> u64 {
    TYPED.load(Ordering::Relaxed)
}

/// Uses the layouts that someone has chosen before. It starts with one that has Latin
/// letters, because the prompt and most passwords need them. Needs unoFS.
pub fn init_layouts() {
    let choice = layouts::load();
    let mut decoder = DECODER.lock();
    decoder.choice = choice;
    decoder.layout = choice.latin();
}

/// The one that counts now, as its place in `layouts::ALL`.
pub fn layout() -> usize {
    DECODER.lock().layout
}

pub fn chosen_layouts() -> Choice {
    DECODER.lock().choice
}

/// Counts from now on, even if it cannot be saved.
pub fn choose_layouts(choice: Choice) -> Result<(), Error> {
    let exists = |place| place < layouts::ALL.len();
    if !exists(choice.first) || !choice.second.is_none_or(exists) {
        return Err(Error::NotFound);
    }
    {
        let mut decoder = DECODER.lock();
        decoder.choice = choice;
        if !choice.has(decoder.layout) {
            decoder.use_layout(choice.first);
        }
    }
    layouts::save(choice)
}

/// Goes to one of the chosen layouts, or to the next one.
pub fn use_layout(place: Option<usize>) -> Result<(), Error> {
    let mut decoder = DECODER.lock();
    let place = place.unwrap_or(decoder.choice.after(decoder.layout));
    if !decoder.choice.has(place) {
        return Err(Error::NotFound);
    }
    decoder.use_layout(place);
    Ok(())
}

/// Handles a code, from any keyboard.
pub fn handle_code(code: u8) {
    let Some((before, input)) = DECODER.lock().decode(code) else {
        return;
    };
    if input.key.is_some() {
        TYPED.store(timer::milliseconds(), Ordering::Relaxed);
    }
    if rest::is_resting() {
        if input.event.is_pressed {
            rest::on_press();
        }
        return;
    }
    // This works whatever the program does with its keys.
    const DELETE: u16 = KeyEvent::EXTENDED | 0x53;
    let held = KeyEvent::CONTROL | KeyEvent::ALT;
    if input.event.code == DELETE && input.event.is_pressed && input.event.held & held == held {
        task::stop_focused(true);
        return;
    }
    if input.key == Some(Key::Stop) {
        task::stop_focused(false);
    }
    let mut keys = KEYS.lock();
    // An accent that did not fit the letter after it comes on its own, and so does
    // the first letter of a key that types two.
    if let Some(character) = before {
        let event = KeyEvent {
            is_pressed: true,
            character,
            ..KeyEvent::NOTHING
        };
        let key = Some(Key::Character(character));
        keys.push(Input { event, key });
    }
    keys.push(input);
    drop(keys);
    task::notify();
}

/// Handles the button that turns the device on. A program that knows all keys, such
/// as a desktop, can ask what to do. Otherwise this turns the device off, and it
/// does that for the second time in a row as well.
pub fn press_power() {
    if rest::is_resting() {
        rest::end();
        return;
    }
    let event = KeyEvent {
        code: KeyEvent::POWER,
        is_pressed: true,
        ..KeyEvent::NOTHING
    };
    let is_waiting = {
        let mut keys = KEYS.lock();
        let is_waiting = keys.has_power();
        keys.push(Input { event, key: None });
        is_waiting
    };
    if is_waiting {
        firmware::power_off();
    }
    task::notify();
}

/// What a code from the keyboard means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Input {
    event: KeyEvent,
    /// What it types, if it does that.
    key: Option<Key>,
}

/// Keys that nobody has asked for yet.
struct KeyQueue {
    keys: [Input; QUEUE_SIZE],
    start: usize,
    length: usize,
}

static KEYS: SpinLock<KeyQueue> = SpinLock::new(KeyQueue {
    keys: [Input {
        event: KeyEvent::NOTHING,
        key: None,
    }; QUEUE_SIZE],
    start: 0,
    length: 0,
});

impl KeyQueue {
    /// Ignores the key if there are too many, like a PC that beeps.
    fn push(&mut self, key: Input) {
        if self.length < QUEUE_SIZE {
            self.keys[(self.start + self.length) % QUEUE_SIZE] = key;
            self.length += 1;
        }
    }

    fn has_power(&self) -> bool {
        (0..self.length)
            .map(|place| &self.keys[(self.start + place) % QUEUE_SIZE])
            .any(|input| input.event.code == KeyEvent::POWER)
    }

    fn pop(&mut self) -> Option<Input> {
        self.length = self.length.checked_sub(1)?;
        let key = self.keys[self.start];
        self.start = (self.start + 1) % QUEUE_SIZE;
        Some(key)
    }

    /// The next one that types something. Whoever asks for that does not want to
    /// know about the others. Control and C are only for those who handle it.
    fn pop_key(&mut self, takes_stop: bool) -> Option<Key> {
        while let Some(input) = self.pop() {
            if let Some(key) = input.key.filter(|&key| takes_stop || key != Key::Stop) {
                return Some(key);
            }
        }
        None
    }
}

/// Is there something for the running task?
pub fn has_events() -> bool {
    task::has_focus() && KEYS.lock().length > 0
}

/// Waits for any key to be pressed or released. Returns nothing at the time
/// `until`, or when the task should stop.
pub fn read_event(until: Option<u64>) -> Option<KeyEvent> {
    let mut input = None;
    task::wait_for(until, || {
        if task::has_focus() {
            input = KEYS.lock().pop();
        }
        input.is_some()
    });
    input.map(|input| input.event)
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
            let mut wants_off = false;
            if task::has_focus() {
                let takes_stop = task::takes_stop();
                let mut keys = KEYS.lock();
                wants_off = keys.has_power();
                key = keys.pop_key(takes_stop);
            }
            if wants_off {
                firmware::power_off();
            }
            key.is_some()
        });
        let is_late = until.is_some_and(|until| timer::milliseconds() >= until);
        if key.is_some() || is_late || task::is_stopping() {
            return key;
        }
    }
}

/// Turns codes into keys.
struct Decoder {
    choice: Choice,
    /// The one that counts now, as its place in `layouts::ALL`.
    layout: usize,
    /// Waits for a letter to go with.
    accent: Option<char>,
    left_shift: bool,
    right_shift: bool,
    control: bool,
    left_alt: bool,
    /// Many layouts use this one for a third character on a key.
    right_alt: bool,
    windows: bool,
    caps_lock: bool,
    /// Holding Caps Lock down repeats its code, which must not switch it again.
    caps_lock_held: bool,
    /// Space switches between layouts, and repeats its code as well.
    space_held: bool,
    /// The last code was a prefix, which gives the next one another meaning.
    extended: bool,
    /// Codes to ignore. Pause sends a long sequence of its own.
    skip: u8,
}

/// The number pad, starting at code 0x47. It always types numbers.
const NUMBER_PAD: &[u8; 12] = b"789-456+1230";

/// Accents that wait for a letter have characters of their own.
fn alone(key: Key) -> Key {
    match key {
        Key::Character(character) => {
            Key::Character(layouts::accent(character).unwrap_or(character))
        }
        key => key,
    }
}

const RELEASED: u8 = 0x80;
const SPACE: u8 = 0x39;

impl Decoder {
    const fn new() -> Self {
        Self {
            choice: Choice::DEFAULT,
            layout: 0,
            accent: None,
            left_shift: false,
            right_shift: false,
            control: false,
            left_alt: false,
            right_alt: false,
            windows: false,
            caps_lock: false,
            caps_lock_held: false,
            space_held: false,
            extended: false,
            skip: 0,
        }
    }

    fn has_third(&self) -> bool {
        self.right_alt && layouts::ALL[self.layout].has_third()
    }

    fn has_alt(&self) -> bool {
        self.left_alt || (self.right_alt && !self.has_third())
    }

    fn held(&self) -> u8 {
        let shift = self.left_shift || self.right_shift;
        [
            (shift, KeyEvent::SHIFT),
            (self.control, KeyEvent::CONTROL),
            (self.has_alt(), KeyEvent::ALT),
            (self.windows, KeyEvent::WINDOWS),
            (self.caps_lock, KeyEvent::CAPS_LOCK),
        ]
        .into_iter()
        .filter(|(is_held, _)| *is_held)
        .fold(0, |held, (_, bit)| held | bit)
    }

    fn use_layout(&mut self, place: usize) {
        self.layout = place;
        self.accent = None;
    }

    /// Returns what the code means, and a character that comes before it.
    fn decode(&mut self, code: u8) -> Option<(Option<char>, Input)> {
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
        // Some keyboards send these around others, as if Shift was used.
        if extended && matches!(code, 0x2A | 0x36) {
            return None;
        }
        if !extended && code == SPACE {
            if pressed && !self.space_held && self.windows {
                self.use_layout(self.choice.after(self.layout));
            }
            self.space_held = pressed;
        }
        let key = self.follow(extended, code, pressed);
        let was_waiting = self.accent.is_some();
        let (accent, key) = match key {
            Some(Key::Character(character)) => self.combine(character),
            // Whatever it does, the accent is forgotten.
            Some(_) => (self.accent.take().and(None), key),
            None => (None, None),
        };
        let (before, key) = match key {
            Some(Key::Character(both)) if let Some((first, second)) = layouts::split(both) => {
                (Some(first), Some(Key::Character(second)))
            }
            _ => (accent, key),
        };
        // Programs that know all keys want the letter then, and not what it does.
        let types = key.filter(|&key| key != Key::Stop);
        let types = types.or_else(|| self.key(extended, code).map(alone));
        let is_waiting = !was_waiting && self.accent.is_some();
        let character = match types {
            Some(key) if pressed && !is_waiting => key.character(),
            _ => '\0',
        };
        let input = Input {
            event: KeyEvent {
                code: u16::from(code) | if extended { KeyEvent::EXTENDED } else { 0 },
                is_pressed: pressed,
                held: self.held(),
                character,
            },
            key,
        };
        Some((before, input))
    }

    /// Puts the accent from before on a character, or keeps this one if it is an
    /// accent itself. Returns what gets typed: the old accent, and then the rest.
    fn combine(&mut self, character: char) -> (Option<char>, Option<Key>) {
        let Some(waiting) = self.accent.take() else {
            if layouts::accent(character).is_some() {
                self.accent = Some(character);
                return (None, None);
            }
            return (None, Some(Key::Character(character)));
        };
        match layouts::combine(waiting, character) {
            Some(both) => (None, Some(Key::Character(both))),
            None => (
                layouts::accent(waiting),
                Some(alone(Key::Character(character))),
            ),
        }
    }

    /// Remembers which keys are held down, and returns what this one types.
    fn follow(&mut self, extended: bool, code: u8, pressed: bool) -> Option<Key> {
        match (extended, code) {
            (false, 0x2A) => self.left_shift = pressed,
            (false, 0x36) => self.right_shift = pressed,
            (_, 0x1D) => self.control = pressed,
            (false, 0x38) => self.left_alt = pressed,
            (true, 0x38) => self.right_alt = pressed,
            (true, 0x5B | 0x5C) => self.windows = pressed,
            (false, 0x3A) => {
                if pressed && !self.caps_lock_held {
                    self.caps_lock = !self.caps_lock;
                }
                self.caps_lock_held = pressed;
            }
            (false, SPACE) if self.windows => {}
            _ if pressed && self.control => {
                let key = self.key(extended, code);
                let is_stop = matches!(key, Some(Key::Character('c' | 'C')));
                return is_stop.then_some(Key::Stop);
            }
            _ if pressed && !self.has_alt() => return self.key(extended, code),
            _ => {}
        }
        None
    }

    fn key(&self, extended: bool, code: u8) -> Option<Key> {
        let shift = self.left_shift || self.right_shift;
        let index = usize::from(code);
        let character = match (extended, code) {
            // These exist twice, with a prefix for the one on the number pad.
            (true, 0x1C) | (false, 0x1C) => return Some(Key::Enter),
            (true, 0x35) => '/',
            (true, _) => return None,
            (false, 0x0E) => return Some(Key::Backspace),
            (false, 0x37) => '*',
            (false, SPACE) if self.windows => return None,
            (false, 0x47..=0x52) => NUMBER_PAD[index - 0x47].into(),
            _ => {
                let layout = layouts::ALL[self.layout];
                // Shortcuts are Latin letters everywhere.
                let is_shortcut = self.control || self.has_alt() || self.windows;
                let layout = if is_shortcut && !layout.has_latin() {
                    layouts::ALL[self.choice.latin()]
                } else {
                    layout
                };
                layout.character(code, shift, self.caps_lock, self.has_third())?
            }
        };
        Some(Key::Character(character))
    }
}

/// The next key, for the tests of the drivers.
pub fn take_key() -> Option<Key> {
    KEYS.lock().pop_key(true)
}

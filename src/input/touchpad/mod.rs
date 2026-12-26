//! Turns fingers on a touchpad into what a mouse would do.
//!
//! - One finger moves the pointer, and goes further when it is fast.
//! - Two fingers scroll, and what is on the screen follows them.
//! - A tap is a click, one with two fingers is a right click, and one with three a
//!   click of the middle button. A finger that comes back right after a tap drags.
//! - Pressing the touchpad down works the same way, and in its bottom right
//!   corner it is a right click as well.
//! - While someone types, a hand can touch it. That is no tap, and only moves the
//!   pointer if it goes further.

mod test;

pub use test::self_test;

use super::keyboard;
use super::mouse::{self, Motion};

/// More than this do not change anything.
pub const MOST_FINGERS: usize = 5;

/// Something on the touchpad. All lengths here are in thousandths of a
/// millimeter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contact {
    /// Stays the same until it is gone.
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub is_down: bool,
    /// And not a palm.
    pub is_finger: bool,
}

const LEFT: u8 = 1 << 0;
const RIGHT: u8 = 1 << 1;
const MIDDLE: u8 = 1 << 2;

/// A tap is shorter than this, in milliseconds.
const LONGEST_TAP: u64 = 220;
/// How long the button stays down after a tap, in case the finger comes back.
const DRAG_WINDOW: u64 = 180;
/// Fingers do not leave at the same time. The last one should not move the
/// pointer.
const AFTER_SCROLLING: u64 = 150;
/// Moving less than this is only the finger rolling a bit.
const SMALLEST_MOVE: i32 = 600;
/// A tap can move as far as this.
const LONGEST_TAP_MOVE: i32 = 2_500;
/// How long after a key someone still types.
const TYPING: u64 = 500;
const WHEEL_STEP: i32 = 4_000;

/// A finger since it came down.
#[derive(Clone, Copy, Default)]
struct Touch {
    id: i32,
    x: i32,
    y: i32,
    /// Where it was when it came down, or when the button changed.
    start: (i32, i32),
    is_moving: bool,
    has_left_start: bool,
    /// It came down while someone typed.
    is_from_typing: bool,
    /// It was a palm at some point.
    is_ignored: bool,
}

/// What to tell the programs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Action {
    x: i32,
    y: i32,
    wheel: i32,
    buttons: u8,
}

pub struct Touchpad {
    size: (i32, i32),
    screen_width: i32,
    touches: [Option<Touch>; MOST_FINGERS],
    /// When the first finger came down, and the most there were since then.
    start: u64,
    most: usize,
    /// Until all fingers are gone, this is not a tap any more.
    is_no_tap: bool,
    /// When two fingers were there for the last time.
    scrolled: Option<u64>,
    last: u64,
    /// When a key was pressed for the last time, if that ever happened.
    typed: Option<u64>,
    /// The button that is pressed down for real.
    pressed: u8,
    /// The one from a tap, and when to let go of it. There is no time while it
    /// drags.
    tapped: u8,
    release: Option<u64>,
    /// Parts of a pixel and of a step of the wheel.
    left_over: (i64, i64),
    wheel: i32,
}

impl Touchpad {
    pub fn new(size: (i32, i32), screen_width: u16) -> Self {
        Self {
            size,
            screen_width: i32::from(screen_width).max(640),
            touches: [None; MOST_FINGERS],
            start: 0,
            most: 0,
            is_no_tap: false,
            scrolled: None,
            last: 0,
            typed: None,
            pressed: 0,
            tapped: 0,
            release: None,
            left_over: (0, 0),
            wheel: 0,
        }
    }

    /// Handles where all fingers are now, at a time in milliseconds.
    pub fn handle(&mut self, contacts: &[Option<Contact>], button: bool, now: u64) {
        self.typed = Some(keyboard::typed_at()).filter(|&time| time > 0);
        self.update(contacts, button, now, &mut tell);
    }

    /// Has to run now and then, for what happens when nothing does.
    pub fn pass_time(&mut self, now: u64) {
        self.let_go(now, &mut tell);
    }

    /// Is there anything to wait for?
    pub fn is_idle(&self) -> bool {
        self.touches.iter().all(Option::is_none) && self.release.is_none()
    }

    fn let_go(&mut self, now: u64, act: &mut impl FnMut(Action)) {
        if self.release.is_some_and(|time| now >= time) {
            self.release = None;
            self.tapped = 0;
            act(self.action());
        }
    }

    fn action(&self) -> Action {
        Action {
            buttons: self.pressed | self.tapped,
            ..Action::default()
        }
    }

    fn fingers(&self) -> impl Iterator<Item = &Touch> {
        self.touches
            .iter()
            .flatten()
            .filter(|touch| !touch.is_ignored)
    }

    fn update(
        &mut self,
        contacts: &[Option<Contact>],
        button: bool,
        now: u64,
        act: &mut impl FnMut(Action),
    ) {
        self.let_go(now, act);
        let passed = now.saturating_sub(self.last).clamp(5, 50) as i64;
        self.last = now;
        let is_typing = self.typed.is_some_and(|time| now < time + TYPING);

        let old = self.touches;
        let count_before = self.fingers().count();
        let was_touched = old.iter().any(Option::is_some);
        self.touches = [None; MOST_FINGERS];
        // How far each of them went.
        let mut moves = [(0, 0); MOST_FINGERS];
        let down = contacts.iter().flatten().filter(|contact| contact.is_down);
        for (place, contact) in down.enumerate().take(MOST_FINGERS) {
            let known = old.iter().flatten().find(|touch| touch.id == contact.id);
            let mut touch = known.copied().unwrap_or(Touch {
                id: contact.id,
                x: contact.x,
                y: contact.y,
                start: (contact.x, contact.y),
                is_from_typing: is_typing,
                ..Touch::default()
            });
            let from_start = (contact.x - touch.start.0)
                .abs()
                .max((contact.y - touch.start.1).abs());
            if touch.is_moving {
                moves[place] = (contact.x - touch.x, contact.y - touch.y);
            }
            let least = if touch.is_from_typing {
                LONGEST_TAP_MOVE
            } else {
                SMALLEST_MOVE
            };
            touch.is_moving |= from_start > least;
            touch.has_left_start |= from_start > LONGEST_TAP_MOVE;
            touch.is_ignored |= !contact.is_finger;
            (touch.x, touch.y) = (contact.x, contact.y);
            self.is_no_tap |= touch.has_left_start || touch.is_ignored;
            self.touches[place] = Some(touch);
        }

        let count = self.fingers().count();
        if count > 0 && count_before == 0 {
            self.start = now;
            self.most = 0;
            // It came back in time, so this could be the start of dragging.
            if self.release.is_some() && self.tapped == LEFT {
                self.release = None;
            }
        }
        self.most = self.most.max(count);

        self.press(button, act);
        self.move_or_scroll(&moves, count, passed, now, act);

        if self.touches.iter().all(Option::is_none) {
            if was_touched {
                self.finish(now, act);
            }
            self.is_no_tap = false;
            self.scrolled = None;
            self.wheel = 0;
        }
    }

    /// Handles the real button below the touchpad.
    fn press(&mut self, button: bool, act: &mut impl FnMut(Action)) {
        if button == (self.pressed != 0) {
            return;
        }
        self.pressed = if button {
            self.is_no_tap = true;
            let (width, height) = self.size;
            let is_in_corner = |touch: &Touch| touch.x > width / 2 && touch.y > height - height / 5;
            match self.fingers().count() {
                1 if self.fingers().any(is_in_corner) => RIGHT,
                0 | 1 => LEFT,
                2 => RIGHT,
                _ => MIDDLE,
            }
        } else {
            0
        };
        // Pressing it moves the finger a bit, but the pointer should stay.
        for touch in self.touches.iter_mut().flatten() {
            touch.start = (touch.x, touch.y);
            touch.is_moving = false;
        }
        act(self.action());
    }

    fn move_or_scroll(
        &mut self,
        moves: &[(i32, i32); MOST_FINGERS],
        count: usize,
        passed: i64,
        now: u64,
        act: &mut impl FnMut(Action),
    ) {
        let fingers = self.touches.iter().zip(moves).filter_map(|(touch, &by)| {
            let touch = touch.as_ref().filter(|touch| !touch.is_ignored)?;
            Some((touch.is_moving, by))
        });
        let mut action = self.action();
        if count == 2 && action.buttons == 0 {
            self.scrolled = Some(now);
            // Both have to go the same way, so this is not just one that rests.
            let (sum, moving) = fingers.fold((0, 0), |(sum, moving), (is_moving, by)| {
                (sum + by.1, moving + i32::from(is_moving))
            });
            self.wheel += if moving == 2 { sum / 2 } else { 0 };
            action.wheel = self.wheel / WHEEL_STEP;
            self.wheel %= WHEEL_STEP;
        } else if count == 1 || (count > 0 && action.buttons != 0) {
            let has_scrolled = |time| now < time + AFTER_SCROLLING;
            if self.scrolled.is_some_and(has_scrolled) {
                return;
            }
            // While one finger holds the button, another one can move.
            let far = |by: (i32, i32)| by.0.abs().max(by.1.abs());
            let by = fingers.map(|(_, by)| by).max_by_key(|&by| far(by));
            (action.x, action.y) = self.accelerate(by.unwrap_or((0, 0)), passed);
        }
        if (action.x, action.y, action.wheel) != (0, 0, 0) {
            act(action);
        }
    }

    /// Returns how many pixels to move. A slow finger can hit small things, and a
    /// fast one gets across the screen at once.
    fn accelerate(&mut self, by: (i32, i32), passed: i64) -> (i32, i32) {
        // In millimeters per second.
        const SLOW: i64 = 40;
        const FAST: i64 = 300;
        // The screen is this wide for a slow finger, and a third for a fast one.
        const SCREEN: i64 = 220_000;
        const PARTS: i64 = 256;

        let (x, y) = (i64::from(by.0), i64::from(by.1));
        let far = x.abs().max(y.abs()) + x.abs().min(y.abs()) / 3;
        let speed = (far / passed).clamp(SLOW, FAST);
        let factor = PARTS + 2 * PARTS * (speed - SLOW) / (FAST - SLOW);
        let unit = SCREEN * PARTS;
        let scale = |by: i64, left_over: &mut i64| {
            let sum = by * factor * i64::from(self.screen_width) + *left_over;
            *left_over = sum % unit;
            (sum / unit) as i32
        };
        (
            scale(x, &mut self.left_over.0),
            scale(y, &mut self.left_over.1),
        )
    }

    /// The last finger is gone. Was that a tap?
    fn finish(&mut self, now: u64, act: &mut impl FnMut(Action)) {
        // A key could also have come while the finger was down.
        let has_typed = self.typed.is_some_and(|time| self.start < time + TYPING);
        let is_tap = !self.is_no_tap && !has_typed && now.saturating_sub(self.start) <= LONGEST_TAP;
        if self.tapped != 0 {
            // It was dragging, or this is the second tap.
            self.tapped = 0;
            self.release = None;
            act(self.action());
        }
        if is_tap && self.pressed == 0 {
            self.tapped = match self.most {
                0 | 1 => LEFT,
                2 => RIGHT,
                _ => MIDDLE,
            };
            act(self.action());
            if self.tapped == LEFT {
                self.release = Some(now + DRAG_WINDOW);
            } else {
                self.tapped = 0;
                act(self.action());
            }
        }
    }
}

fn tell(action: Action) {
    mouse::handle(Motion::By(action.x, action.y), action.wheel, action.buttons);
}

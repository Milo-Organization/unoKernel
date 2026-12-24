//! The pointer on the screen. Every mouse, tablet and touchpad moves the same
//! one, whichever driver they have.

use crate::power::rest;
use crate::util::sync::SpinLock;
use crate::{console::log, process::task};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// To the right and down.
    By(i32, i32),
    /// To a place, where the screen has 65536 steps in both directions.
    To(u16, u16),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// In pixels, from the top left of the screen.
    pub x: u16,
    pub y: u16,
    /// A bit for each button: left, right, middle, and others.
    pub buttons: u8,
    /// Goes up when the wheel turns away from the person, and down when it turns
    /// back. Starts over at either end, and so does the next one.
    pub wheel: u8,
    /// How often any button was pressed.
    pub presses: u8,
}

/// How many changes of the buttons are kept for programs that are busy.
const KEPT: usize = 16;

struct Pointer {
    state: State,
    /// The states before and after the last times that a button went down or
    /// up, the newest first. A quick click would be lost without them.
    changes: [(State, State); KEPT],
    width: u16,
    height: u16,
}

const START: State = State {
    x: 0,
    y: 0,
    buttons: 0,
    wheel: 0,
    presses: 0,
};

static POINTER: SpinLock<Pointer> = SpinLock::new(Pointer {
    state: START,
    changes: [(START, START); KEPT],
    width: 1,
    height: 1,
});

/// Puts the pointer into the middle of the screen.
pub fn set_screen_size(width: usize, height: usize) {
    let fit = |size: usize| size.clamp(1, u16::MAX.into()) as u16;
    let mut pointer = POINTER.lock();
    (pointer.width, pointer.height) = (fit(width), fit(height));
    pointer.state.x = pointer.width / 2;
    pointer.state.y = pointer.height / 2;
}

pub fn screen_size() -> (u16, u16) {
    let pointer = POINTER.lock();
    (pointer.width, pointer.height)
}

pub fn state() -> State {
    POINTER.lock().state
}

/// What comes after the state that a program knows: the next time that a button
/// changed, or else how things are now.
pub fn after(known: State) -> State {
    POINTER.lock().after(known)
}

impl Pointer {
    fn after(&self, known: State) -> State {
        let buttons = |state: &State| (state.buttons, state.presses);
        // A program that has not seen the mouse yet starts with now.
        let next = (known != State::default())
            .then(|| {
                self.changes
                    .iter()
                    .find(|(before, after)| before != after && buttons(before) == buttons(&known))
            })
            .flatten();
        next.map_or(self.state, |&(_, after)| after)
    }

    fn update(&mut self, motion: Motion, wheel: i32, buttons: u8) {
        let before = self.state;
        let (width, height) = (self.width, self.height);
        let state = &mut self.state;
        let add = |place: u16, change: i32, size: u16| {
            let place = i32::from(place).saturating_add(change);
            place.clamp(0, i32::from(size) - 1) as u16
        };
        let scale = |place: u16, size: u16| {
            (u32::from(place) * (u32::from(size) - 1) / u32::from(u16::MAX)) as u16
        };
        (state.x, state.y) = match motion {
            Motion::By(x, y) => (add(state.x, x, width), add(state.y, y, height)),
            Motion::To(x, y) => (scale(x, width), scale(y, height)),
        };
        state.wheel = state.wheel.wrapping_add(wheel as u8);
        let pressed = buttons & !state.buttons;
        state.presses = state.presses.wrapping_add(pressed.count_ones() as u8);
        state.buttons = buttons;
        if before.buttons != buttons {
            self.changes.rotate_right(1);
            self.changes[0] = (before, self.state);
        }
    }
}

/// Handles a report from any device. The wheel is positive if it turned away
/// from the person.
pub fn handle(motion: Motion, wheel: i32, buttons: u8) {
    if rest::is_resting() {
        // Moving is not enough, because someone could just bump into the table.
        if buttons != 0 {
            rest::on_press();
        }
        return;
    }
    let (before, after) = {
        let mut pointer = POINTER.lock();
        let before = pointer.state;
        pointer.update(motion, wheel, buttons);
        (before, pointer.state)
    };
    if before != after {
        log::show_pointer(after.x.into(), after.y.into());
        task::notify();
    }
}

pub fn self_test() {
    let mut pointer = Pointer {
        state: State {
            x: 5,
            y: 5,
            ..START
        },
        changes: [(START, START); KEPT],
        width: 100,
        height: 50,
    };
    let mut check = |motion, wheel, buttons, expected: (u16, u16, u8, u8)| {
        pointer.update(motion, wheel, buttons);
        let State {
            x,
            y,
            wheel,
            presses,
            ..
        } = pointer.state;
        assert_eq!((x, y, wheel, presses), expected);
    };
    check(Motion::By(3, -2), 1, 0b1, (8, 3, 1, 1));
    // Holding a button is not another press, but adding two more is.
    check(Motion::By(-100, 1), -2, 0b111, (0, 4, 255, 3));
    check(Motion::By(i32::MAX, i32::MAX), 0, 0, (99, 49, 255, 3));
    check(Motion::To(0, 0), 0, 0, (0, 0, 255, 3));
    check(Motion::To(u16::MAX, u16::MAX), 0, 0, (99, 49, 255, 3));

    // Someone who was busy during a click still gets all of it, where it was.
    let known = pointer.state;
    pointer.update(Motion::By(-9, 0), 0, 1);
    pointer.update(Motion::By(0, -9), 0, 0);
    pointer.update(Motion::By(-50, 0), 0, 0);
    let down = pointer.after(known);
    assert_eq!((down.x, down.y, down.buttons), (90, 49, 1));
    let up = pointer.after(down);
    assert_eq!((up.x, up.y, up.buttons), (90, 40, 0));
    assert_eq!(pointer.after(up), pointer.state);
    assert_eq!(pointer.after(pointer.state), pointer.state);
    assert_eq!(pointer.after(START), pointer.state);
}

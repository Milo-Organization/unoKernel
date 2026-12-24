//! The pointer on the screen. Every mouse, tablet and touchpad moves the same
//! one, whichever driver they have.

use crate::util::sync::SpinLock;
use crate::{console::log, process::task};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// To the right and down.
    By(i32, i32),
    /// To a place, where the screen has 65536 steps in both directions.
    To(u16, u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

struct Pointer {
    state: State,
    width: u16,
    height: u16,
}

static POINTER: SpinLock<Pointer> = SpinLock::new(Pointer {
    state: State {
        x: 0,
        y: 0,
        buttons: 0,
        wheel: 0,
        presses: 0,
    },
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

impl Pointer {
    fn update(&mut self, motion: Motion, wheel: i32, buttons: u8) {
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
    }
}

/// Handles a report from any device. The wheel is positive if it turned away
/// from the person.
pub fn handle(motion: Motion, wheel: i32, buttons: u8) {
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
            buttons: 0,
            wheel: 0,
            presses: 0,
        },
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
}

//! What the pointer does: clicks, double clicks, and which of many things it is
//! over.

use super::Touch;

/// Finds out when someone clicks, from the events for the mouse.
#[derive(Default)]
pub struct Clicks {
    is_down: bool,
    last: Option<(i32, i32, u64)>,
}

/// The left button went down here. `is_double` is for the second of two clicks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Click {
    pub x: i32,
    pub y: i32,
    pub is_double: bool,
}

impl Clicks {
    pub fn update(&mut self, x: i32, y: i32, buttons: u8) -> Option<Click> {
        let was_down = self.is_down;
        self.is_down = buttons & 1 != 0;
        // Asking for the time only when it is needed.
        (!was_down && self.is_down).then(|| self.click_at(x, y, super::super::uptime()))
    }

    fn click_at(&mut self, x: i32, y: i32, now: u64) -> Click {
        const LONGEST: u64 = 450;

        let is_double = self.last.is_some_and(|(old_x, old_y, since)| {
            now.saturating_sub(since) < LONGEST && x.abs_diff(old_x) < 6 && y.abs_diff(old_y) < 6
        });
        // A third click starts from the beginning.
        self.last = (!is_double).then_some((x, y, now));
        Click { x, y, is_double }
    }
}

/// Keeps track of which thing the pointer is over, and which one is held down.
/// The program says what is under the pointer, with a name of its own for it.
#[derive(Clone, Copy, Debug)]
pub struct Hover<T> {
    over: Option<T>,
    held: Option<T>,
    is_down: bool,
}

impl<T> Default for Hover<T> {
    fn default() -> Self {
        Self {
            over: None,
            held: None,
            is_down: false,
        }
    }
}

impl<T: Copy + PartialEq> Hover<T> {
    /// Returns whether something looks different now, and what was clicked: a
    /// button that went down and up again on the same thing.
    pub fn update(&mut self, under: Option<T>, buttons: u8) -> (bool, Option<T>) {
        let is_down = buttons & 1 != 0;
        let before = (self.over, self.held);
        let mut clicked = None;
        if is_down && !self.is_down {
            self.held = under;
        } else if !is_down && self.is_down {
            clicked = self.held.filter(|&held| under == Some(held));
            self.held = None;
        }
        self.is_down = is_down;
        self.over = under;
        (before != (self.over, self.held), clicked)
    }

    pub fn touch(&self, thing: T) -> Touch {
        let is_over = self.over == Some(thing);
        match self.held {
            Some(held) if held == thing && is_over => Touch::Pressed,
            Some(_) => Touch::None,
            None if is_over => Touch::Over,
            None => Touch::None,
        }
    }

    /// The thing that the button went down on, while it is down.
    pub fn held(&self) -> Option<T> {
        self.held
    }

    pub fn over(&self) -> Option<T> {
        self.over
    }

    /// Forgets everything, when what is in the window changes.
    pub fn clear(&mut self) {
        self.over = None;
        self.held = None;
    }
}

//! Changing the keyboard, and moving the clock, also while a button for that is
//! held down.

use super::Settings;
use super::clock::MOST_SHIFT;
use super::keyboard::{self, MOST_TRIED};
use super::view::Target;
use uno::screen::KeyEvent;
use uno::system::{ChosenLayouts, PowerSaver};
use uno::{keys, system};

/// How long a button is held before it repeats, and how often it does then, in
/// milliseconds.
const BEFORE_REPEAT: u64 = 450;
const REPEAT: u64 = 110;

impl Settings {
    /// Moves the clock by some minutes, from where it is.
    pub(super) fn move_clock(&mut self, minutes: i32) {
        let shift = self.view.model.shift.saturating_add(minutes);
        self.set_shift(shift.clamp(-MOST_SHIFT, MOST_SHIFT));
    }

    /// The list changes the first or the second layout from now on. It starts near
    /// the one that is chosen.
    pub(super) fn open_slot(&mut self, is_second: bool) {
        self.view.is_second = is_second;
        self.view.first = keyboard::chosen_row(&self.view).saturating_sub(2);
        self.is_dirty = true;
    }

    pub(super) fn choose_layout(&mut self, row: usize) {
        let ChosenLayouts { first, second, .. } = self.view.model.chosen_layouts;
        let number = keyboard::layout_in(&self.view, row);
        let (first, second) = match (self.view.is_second, number) {
            // One that is chosen already changes places with the other one.
            (false, Some(number)) if second == Some(number) => (number, Some(first)),
            (true, Some(number)) if first == number => (second.unwrap_or(first), Some(number)),
            (false, number) => (number.unwrap_or(first), second),
            (true, number) => (first, number),
        };
        let second = second.filter(|&second| second != first);
        self.view.is_unsaved = system::choose_layouts(first, second).is_err();
        // So that the keys can be tried at once.
        let _ = system::use_layout(Some(number.unwrap_or(first)));
        self.view.tried.clear();
        self.refresh();
        self.is_dirty = true;
    }

    /// Changes when the device saves power.
    pub(super) fn save_power(&mut self, saver: PowerSaver) {
        if system::set_power_saver(saver).is_err() {
            self.say("This only counts until the device starts again".into());
        }
        self.refresh();
        self.is_dirty = true;
    }

    /// Shows what the keys type now.
    pub(super) fn try_key(&mut self, key: KeyEvent) {
        if key.held & KeyEvent::WINDOWS != 0 {
            return;
        }
        let tried = &mut self.view.tried;
        if key.code == keys::BACKSPACE {
            tried.pop();
        } else if !key.character.is_control() && key.held & (KeyEvent::CONTROL | KeyEvent::ALT) == 0
        {
            tried.push(key.character);
        }
        if tried.chars().count() > MOST_TRIED {
            tried.remove(0);
        }
    }

    pub(super) fn set_shift(&mut self, shift: i32) {
        if shift == self.view.model.shift {
            return;
        }
        // Without a disk it still counts, but only until a restart.
        self.view.is_unsaved = system::set_clock_shift(shift).is_err();
        self.refresh();
        self.is_dirty = true;
    }

    /// The button went down on minus or plus.
    pub(super) fn start_repeating(&mut self, minutes: i32) {
        self.move_clock(minutes);
        self.repeat_at = Some(uno::uptime() + BEFORE_REPEAT);
    }

    /// Does it again if the button is still held. Returns when to look next.
    pub(super) fn repeat(&mut self, now: u64) -> Option<u64> {
        let at = self.repeat_at?;
        let Some(Target::Step(minutes)) = self.view.hover.held() else {
            self.repeat_at = None;
            return None;
        };
        if now >= at {
            // Not while the pointer has left the button.
            if self.view.hover.over() == Some(Target::Step(minutes)) {
                self.move_clock(minutes);
            }
            self.repeat_at = Some(now + REPEAT);
        }
        self.repeat_at
    }
}

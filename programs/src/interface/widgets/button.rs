//! Buttons with a text, and round ones with only an icon.

use super::{Touch, Ui, clamped};
use crate::graphics::drawing::{Area, Canvas};
use crate::graphics::icons::Icon;
use crate::graphics::text::{self, Style};

pub const BUTTON_HEIGHT: i32 = 36;

const ICON: i32 = 18;
const GAP: i32 = 8;

/// How much a button stands out.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    /// The one thing that someone is most likely to do.
    #[default]
    Filled,
    Tonal,
    /// Only the text, for what is less important.
    Text,
    /// For what cannot be undone.
    Danger,
}

#[derive(Clone, Copy, Debug)]
pub struct Button<'a> {
    pub text: &'a str,
    pub icon: Option<Icon>,
    pub kind: Kind,
    pub touch: Touch,
    /// It cannot be used right now.
    pub is_off: bool,
    /// The keys go to it, which a ring shows.
    pub has_focus: bool,
}

impl<'a> Button<'a> {
    pub fn new(text: &'a str, kind: Kind) -> Self {
        Self {
            text,
            icon: None,
            kind,
            touch: Touch::None,
            is_off: false,
            has_focus: false,
        }
    }

    /// How wide it has to be for its text and icon.
    pub fn width(&self) -> i32 {
        let space = if self.kind == Kind::Text { 28 } else { 44 };
        let icon = if self.icon.is_some() { ICON + GAP } else { 0 };
        text::width(Style::LABEL, self.text).saturating_add(space + icon)
    }

    /// The area is usually `BUTTON_HEIGHT` high.
    pub fn draw(&self, canvas: &mut Canvas, ui: &Ui, area: Area) {
        let area = clamped(area);
        let scheme = &ui.scheme;
        let (mut color, mut on) = match self.kind {
            Kind::Filled => (Some(scheme.primary), scheme.on_primary),
            Kind::Tonal => (
                Some(scheme.secondary_container),
                scheme.on_secondary_container,
            ),
            Kind::Text => (None, scheme.primary),
            Kind::Danger => (Some(scheme.error), scheme.on_error),
        };
        // Pressing squeezes it a bit.
        let body = if self.touch == Touch::Pressed {
            area.inside(1)
        } else {
            area
        };
        let radius = if self.touch == Touch::Pressed {
            12
        } else {
            i32::MAX / 2
        };
        if self.has_focus {
            canvas.round_line(area.inside(-4), i32::MAX / 2, 2, scheme.on_surface, 256);
        }
        if self.is_off {
            if color.is_some() {
                canvas.round(body, radius, scheme.on_surface, 26);
                color = None;
            }
            on = scheme.outline;
        }
        match color {
            Some(color) => {
                canvas.round(body, radius, ui.touched(color, on, self.touch), 256);
            }
            None if !self.is_off && self.touch != Touch::None => {
                let strength = if self.touch == Touch::Over { 26 } else { 46 };
                canvas.round(body, radius, on, strength);
            }
            None => {}
        }
        let words = text::width(Style::LABEL, self.text);
        let icon = if self.icon.is_some() { ICON + GAP } else { 0 };
        let full = words.saturating_add(icon);
        let mut x = body
            .x
            .saturating_add((body.width.saturating_sub(full) / 2).max(8));
        if let Some(picture) = self.icon {
            let place = Area::new(x, body.y, ICON, body.height);
            canvas.icon(place, ICON, picture, on);
            x = x.saturating_add(icon);
        }
        let room = body.right().saturating_sub(x).saturating_sub(8);
        let place = Area::new(x, body.y, words.min(room), body.height);
        canvas.write_left(place, Style::LABEL, self.text, on);
    }
}

/// A round button with only an icon.
#[derive(Clone, Copy, Debug)]
pub struct IconButton {
    pub icon: Icon,
    /// What it stands for is on. It becomes a rounded square then.
    pub is_chosen: bool,
    pub touch: Touch,
    pub is_off: bool,
}

impl IconButton {
    pub fn new(icon: Icon) -> Self {
        Self {
            icon,
            is_chosen: false,
            touch: Touch::None,
            is_off: false,
        }
    }

    /// The area is usually 36 wide and high.
    pub fn draw(&self, canvas: &mut Canvas, ui: &Ui, area: Area) {
        let area = clamped(area);
        let scheme = &ui.scheme;
        let body = if self.touch == Touch::Pressed {
            area.inside(1)
        } else {
            area
        };
        let radius = if self.is_chosen || self.touch == Touch::Pressed {
            12
        } else {
            i32::MAX / 2
        };
        let mut on = scheme.on_surface_quiet;
        if self.is_off {
            on = scheme.outline;
        } else if self.is_chosen {
            on = scheme.on_secondary_container;
            let color = ui.touched(scheme.secondary_container, on, self.touch);
            canvas.round(body, radius, color, 256);
        } else if self.touch != Touch::None {
            let strength = if self.touch == Touch::Over { 24 } else { 42 };
            canvas.round(body, radius, scheme.on_surface, strength);
            on = scheme.on_surface;
        }
        canvas.icon(area, 20, self.icon, on);
    }
}

/// A button for programs that have no `Ui`, with the default look. Making that
/// takes a while, so anything that draws often should use `Button`.
pub fn draw_button(canvas: &mut Canvas, area: Area, text: &str, is_chosen: bool) {
    let kind = if is_chosen { Kind::Filled } else { Kind::Tonal };
    Button::new(text, kind).draw(canvas, &Ui::default(), area);
}

//! Things that many windows have in them, so that they look the same. All of
//! them take their colors from a `Ui`, and none of them needs a heap.
//!
//! A program keeps the state (what is chosen, how far a switch has moved) and
//! asks for it to be drawn. Where something is, an `Area` says, which is also
//! what the program compares the pointer with.

// The paths also work when a test includes this file from another place.
#[path = "button.rs"]
mod button;
#[path = "clicks.rs"]
mod clicks;
#[path = "controls.rs"]
mod controls;
#[path = "dialog.rs"]
mod dialog;
#[path = "field.rs"]
mod field;
#[path = "list.rs"]
mod list;
#[path = "wrap.rs"]
mod wrap;

pub use button::{BUTTON_HEIGHT, Button, IconButton, Kind, draw_button};
pub use clicks::{Click, Clicks, Hover};
pub use controls::{
    SLIDER_HEIGHT, SWITCH_HEIGHT, SWITCH_WIDTH, segment_area, slider_value, value_width,
};
pub use dialog::{Dialog, DialogAreas, Question};
pub use field::{FIELD_HEIGHT, TextField};
pub use list::{GROUP_GAP, NavItem, Row, Scroll, group_corners};
pub use wrap::wrapped;

use super::color::{Look, Scheme};
use super::drawing::{Area, mix};

/// What the widgets need to know about how things should look. Making one takes
/// a while, so keep it until the look changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ui {
    pub look: Look,
    pub scheme: Scheme,
}

impl Default for Ui {
    fn default() -> Self {
        Self::new(Look::default())
    }
}

/// What the pointer does to a thing, for lighter and pressed colors.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Touch {
    #[default]
    None,
    Over,
    Pressed,
}

impl Ui {
    pub fn new(look: Look) -> Self {
        Self {
            look,
            scheme: Scheme::new(look),
        }
    }

    /// Takes the look if it is another one. Returns whether it was.
    pub fn follow(&mut self, look: Look) -> bool {
        let is_new = look != self.look;
        if is_new {
            *self = Self::new(look);
        }
        is_new
    }

    /// The color of a thing that is touched: a bit of the color that is on it
    /// gets mixed in.
    pub fn touched(&self, color: u32, on_it: u32, touch: Touch) -> u32 {
        let amount = match touch {
            Touch::None => 0,
            Touch::Over => 22,
            Touch::Pressed => 40,
        };
        mix(color, on_it, amount)
    }
}

/// Further out than any screen reaches.
const FAR: i32 = 1 << 24;

/// The same area as far as anyone can see, but with numbers that are small
/// enough to add to each other.
fn clamped(area: Area) -> Area {
    Area::new(
        area.x.clamp(-FAR, FAR),
        area.y.clamp(-FAR, FAR),
        area.width.clamp(0, FAR),
        area.height.clamp(0, FAR),
    )
}

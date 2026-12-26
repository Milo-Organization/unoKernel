//! A question in front of everything else: a card with a title, a text, maybe a
//! line to type, and up to three buttons.

use super::{BUTTON_HEIGHT, Button, FIELD_HEIGHT, Hover, Kind, TextField, Ui, clamped, wrapped};
use crate::graphics::drawing::{Area, Canvas};
use crate::graphics::icons::Icon;
use crate::graphics::text::Style;
use crate::interface::keys;
use crate::interface::motion::Spring;
use crate::interface::screen::KeyEvent;

const WIDTH: i32 = 420;
const SIDE: i32 = 24;
const MOST_BUTTONS: usize = 3;
const MOST_LINES: usize = 4;

/// What the dialog asks. The first button is the one that changes nothing, which
/// Escape presses. The last one is what Enter does in the line to type.
#[derive(Clone, Copy, Debug)]
pub struct Question<'a> {
    pub icon: Option<Icon>,
    pub title: &'a str,
    pub text: &'a str,
    pub buttons: &'a [(&'a str, Kind)],
}

/// Where the parts of a dialog are.
#[derive(Clone, Copy, Debug, Default)]
pub struct DialogAreas {
    pub card: Area,
    pub field: Area,
    pub buttons: [Area; MOST_BUTTONS],
}

/// What someone has done in the dialog so far.
#[derive(Clone)]
pub struct Dialog {
    pub field: Option<TextField>,
    /// The button that Enter presses, or `None` for the line to type.
    pub focus: Option<usize>,
    hover: Hover<usize>,
    /// From 0 to 256, for growing in.
    grow: Spring,
}

impl Dialog {
    /// With a line to type, the keys go there first.
    pub fn typing(field: TextField) -> Self {
        Self::new(Some(field), None)
    }

    /// Without one, a button is chosen.
    pub fn asking(focus: usize) -> Self {
        Self::new(None, Some(focus))
    }

    fn new(field: Option<TextField>, focus: Option<usize>) -> Self {
        let mut grow = Spring::new(0, 75, 420);
        grow.go_to(256);
        Self {
            field,
            focus,
            hover: Hover::default(),
            grow,
        }
    }

    /// Lets some time pass. Returns whether it still grows.
    pub fn step(&mut self, milliseconds: u32) -> bool {
        self.grow.step(milliseconds)
    }

    /// The text of the line to type.
    pub fn text(&self) -> impl Iterator<Item = char> {
        self.field.iter().flat_map(TextField::text)
    }

    fn height_of_text(question: &Question, width: i32) -> i32 {
        let lines = wrapped(Style::BODY, question.text, width).take(MOST_LINES);
        lines.count() as i32 * Style::BODY.line_height()
    }

    /// Where everything is once it has grown, in a window of this area.
    pub fn areas(&self, window: Area, question: &Question) -> DialogAreas {
        let window = clamped(window);
        let width = (window.width - 32).clamp(0, WIDTH);
        let mut height = SIDE + Style::TITLE.line_height() + 8;
        height += Self::height_of_text(question, width - 2 * SIDE);
        if question.icon.is_some() {
            height += 40;
        }
        if self.field.is_some() {
            height += 12 + FIELD_HEIGHT;
        }
        height += 24 + BUTTON_HEIGHT + SIDE - 4;
        let card = Area::new(
            window.x + (window.width - width) / 2,
            window.y + ((window.height - height) / 2).max(0),
            width,
            height,
        );
        let mut areas = DialogAreas {
            card,
            ..DialogAreas::default()
        };
        let bottom = card.bottom() - SIDE + 4 - BUTTON_HEIGHT;
        areas.field = Area::new(
            card.x + SIDE,
            bottom - 24 - FIELD_HEIGHT,
            width - 2 * SIDE,
            if self.field.is_some() {
                FIELD_HEIGHT
            } else {
                0
            },
        );
        let mut right = card.right() - SIDE + 4;
        let count = question.buttons.len().min(MOST_BUTTONS);
        for place in (0..count).rev() {
            let (text, kind) = question.buttons[place];
            let width = Button::new(text, kind).width().max(72);
            right -= width;
            areas.buttons[place] = Area::new(right, bottom, width, BUTTON_HEIGHT);
            right -= 8;
        }
        areas
    }

    /// Draws over the whole window: what is behind gets dark, and the card
    /// grows in.
    pub fn draw(&self, canvas: &mut Canvas, ui: &Ui, window: Area, question: &Question) {
        let scheme = &ui.scheme;
        let part = self.grow.value().clamp(0, 300);
        canvas.dim(window, 0, part.min(256) as u32 * 130 / 256);
        let areas = self.areas(window, question);
        let card = areas.card;
        // It starts a bit smaller and a bit higher.
        let (less_x, less_y) = (
            (256 - part) * card.width / 2048,
            (256 - part) * card.height / 1024,
        );
        let shown = Area::new(
            card.x + less_x,
            card.y + less_y / 2,
            card.width - 2 * less_x,
            card.height - less_y,
        );
        canvas.shadow(shown, 28, 32, 10, 0, 100);
        canvas.round(shown, 28, scheme.container_high, 256);
        let clip = canvas.clip;
        canvas.clip = clip.overlap(&shown);
        // What is in the card moves with its edges.
        let top = shown.y - card.y;
        let down = shown.bottom() - card.bottom();
        let (x, width) = (card.x + SIDE, card.width - 2 * SIDE);
        let mut y = card.y + SIDE + top;
        if let Some(icon) = question.icon {
            let place = Area::new(x, y, width, 28);
            canvas.icon(place, 28, icon, scheme.primary);
            y += 40;
        }
        let height = Style::TITLE.line_height();
        let place = Area::new(x, y, width, height);
        // With an icon on top, everything else is in the middle below it.
        let is_centered = question.icon.is_some();
        let write = |canvas: &mut Canvas, place, style, text, color| {
            if is_centered {
                canvas.write_in(place, style, text, color);
            } else {
                canvas.write_left(place, style, text, color);
            }
        };
        write(
            canvas,
            place,
            Style::TITLE,
            question.title,
            scheme.on_surface,
        );
        y += height + 8;
        for line in wrapped(Style::BODY, question.text, width).take(MOST_LINES) {
            let height = Style::BODY.line_height();
            let place = Area::new(x, y, width, height);
            write(canvas, place, Style::BODY, line, scheme.on_surface_quiet);
            y += height;
        }
        if let Some(field) = &self.field {
            let place = areas.field.moved(0, down);
            field.draw_in(canvas, ui, place, self.focus.is_none());
        }
        let buttons = question.buttons.iter().take(MOST_BUTTONS);
        for (place, &(text, kind)) in buttons.enumerate() {
            let mut button = Button::new(text, kind);
            button.touch = self.hover.touch(place);
            button.has_focus = self.focus == Some(place);
            button.draw(canvas, ui, areas.buttons[place].moved(0, down));
        }
        canvas.clip = clip;
    }

    /// Returns the button that a key presses.
    pub fn press(&mut self, key: KeyEvent, question: &Question) -> Option<usize> {
        if !key.is_pressed {
            return None;
        }
        let last = question.buttons.len().clamp(1, MOST_BUTTONS) - 1;
        match key.code {
            keys::ESCAPE => return Some(0),
            keys::ENTER => return Some(self.focus.unwrap_or(last)),
            keys::TAB => {
                let back = key.held & KeyEvent::SHIFT != 0;
                let first = self.field.as_ref().map(|_| None);
                self.focus = match (self.focus, back) {
                    (None, false) => Some(0),
                    (None, true) => Some(last),
                    (Some(0), true) => first.unwrap_or(Some(last)),
                    (Some(place), true) => Some(place - 1),
                    (Some(place), false) if place >= last => first.unwrap_or(Some(0)),
                    (Some(place), false) => Some(place + 1),
                };
            }
            keys::LEFT if self.focus.is_some() => {
                self.focus = self.focus.map(|place| place.saturating_sub(1));
            }
            keys::RIGHT if self.focus.is_some() => {
                self.focus = self.focus.map(|place| (place + 1).min(last));
            }
            _ => {
                if let (Some(field), None) = (&mut self.field, self.focus) {
                    field.press(key);
                }
            }
        }
        None
    }

    /// The pointer moved, or a button changed. Returns whether to draw again,
    /// and the button that was clicked.
    pub fn point(
        &mut self,
        window: Area,
        question: &Question,
        pointer: (i32, i32),
        buttons: u8,
    ) -> (bool, Option<usize>) {
        let areas = self.areas(window, question);
        let count = question.buttons.len().min(MOST_BUTTONS);
        let under = (0..count).find(|&i| areas.buttons[i].contains(pointer.0, pointer.1));
        let (mut changed, clicked) = self.hover.update(under, buttons);
        if buttons & 1 != 0
            && areas.field.contains(pointer.0, pointer.1)
            && let Some(field) = &mut self.field
        {
            field.click(areas.field, pointer.0);
            self.focus = None;
            changed = true;
        }
        (changed, clicked)
    }
}

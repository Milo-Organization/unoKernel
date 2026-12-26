//! What the window of the editor looks like. This only draws, so that it can be
//! tried without the system.

use super::buffer::{Buffer, Place};
use alloc::format;
use alloc::string::String;
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::text::{self, Style};
use uno::widgets::{Button, Dialog, Hover, IconButton, Kind, Question, Scroll, Ui};

pub const TOP: i32 = 52;
pub const STATUS: i32 = 30;
/// From one line to the next.
pub const LINE: i32 = 20;
const PADDING: i32 = 8;
/// The room for the scroll bar at the right of the text.
const BAR: i32 = 14;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Save,
    Copy,
    Paste,
    ScrollBar,
}

/// What someone is being asked.
pub enum Asking {
    /// Where to save it, and whether to close the window after that.
    Path(Dialog, bool),
    Close(Dialog),
}

impl Asking {
    pub fn question(is_close: bool) -> Question<'static> {
        if is_close {
            Question {
                icon: Some(Icon::SAVE),
                title: "Save the changes?",
                text: "Without saving, the changes are lost.",
                buttons: &[
                    ("Stay", Kind::Text),
                    ("Discard", Kind::Danger),
                    ("Save", Kind::Filled),
                ],
            }
        } else {
            Question {
                icon: Some(Icon::SAVE),
                title: "Save as",
                text: "Where should the file go?",
                buttons: &[("Cancel", Kind::Text), ("Save", Kind::Filled)],
            }
        }
    }

    pub fn parts(&mut self) -> (&mut Dialog, Question<'static>) {
        match self {
            Self::Path(dialog, _) => (dialog, Self::question(false)),
            Self::Close(dialog) => (dialog, Self::question(true)),
        }
    }
}

pub struct View {
    pub buffer: Buffer,
    /// Empty for a file that has no name yet.
    pub path: String,
    pub message: String,
    pub hover: Hover<Target>,
    pub asking: Option<Asking>,
}

/// The width and height of one character.
fn cell() -> (i32, i32) {
    let (width, height) = text::cell(Style::CODE);
    (width.max(1), height)
}

/// The part of a line that is in the window.
fn visible(line: &[char], start: usize, columns: usize) -> String {
    let characters = line.iter().skip(start).take(columns + 1);
    // Tabs from other systems only take one place.
    let shown = characters.map(|&c| if c.is_control() { ' ' } else { c });
    shown.collect()
}

impl View {
    pub fn card(window: Area) -> Area {
        Area::new(8, TOP, window.width - 16, window.height - TOP - STATUS)
    }

    /// How wide the line numbers and the room around them are.
    fn gutter(&self) -> i32 {
        let digits = self.buffer.lines.len().max(1).ilog10() as i32 + 1;
        digits.max(2) * cell().0 + 28
    }

    /// Where the characters are.
    pub fn text_area(&self, window: Area) -> Area {
        let card = Self::card(window);
        let gutter = self.gutter();
        Area::new(
            card.x + gutter,
            card.y + PADDING,
            card.width - gutter - BAR,
            card.height - 2 * PADDING,
        )
    }

    pub fn rows(&self, window: Area) -> usize {
        (self.text_area(window).height / LINE).max(1) as usize
    }

    pub fn columns(&self, window: Area) -> usize {
        (self.text_area(window).width / cell().0).max(1) as usize
    }

    /// The character that is closest to a point.
    pub fn place_at(&self, window: Area, x: i32, y: i32) -> Place {
        let area = self.text_area(window);
        let first = self.buffer.first;
        let row = (y.saturating_sub(area.y) / LINE).max(0) as usize;
        let line = first.0.saturating_add(row).min(self.buffer.lines.len() - 1);
        let shown = visible(&self.buffer.lines[line], first.1, self.columns(window));
        let column = text::place_at(Style::CODE, &shown, x.saturating_sub(area.x));
        (line, first.1 + column)
    }

    pub fn scroll(&self, window: Area) -> Scroll {
        Scroll {
            total: self.buffer.lines.len(),
            shown: self.rows(window),
            first: self.buffer.first.0,
        }
    }

    pub fn bar_area(window: Area) -> Area {
        let card = Self::card(window);
        Area::new(card.right() - 13, card.y + 12, 12, card.height - 24)
    }

    fn save_button(&self) -> Button<'static> {
        let kind = if self.buffer.is_changed {
            Kind::Filled
        } else {
            Kind::Tonal
        };
        let mut button = Button::new("Save", kind);
        button.icon = Some(Icon::SAVE);
        button.touch = self.hover.touch(Target::Save);
        button
    }

    fn button_area(&self, window: Area, target: Target) -> Area {
        let width = self.save_button().width();
        let save = Area::new(window.width - 12 - width, 8, width, 36);
        match target {
            Target::Save => save,
            Target::Paste => Area::new(save.x - 44, 8, 36, 36),
            Target::Copy => Area::new(save.x - 84, 8, 36, 36),
            Target::ScrollBar => Area::default(),
        }
    }

    pub fn target(&self, window: Area, x: i32, y: i32) -> Option<Target> {
        for target in [Target::Save, Target::Copy, Target::Paste] {
            if self.button_area(window, target).contains(x, y) {
                return Some(target);
            }
        }
        let scroll = self.scroll(window);
        (scroll.total > scroll.shown && Self::bar_area(window).contains(x, y))
            .then_some(Target::ScrollBar)
    }

    pub fn name(&self) -> &str {
        let name = self.path.rsplit('/').next().filter(|name| !name.is_empty());
        name.unwrap_or("New file")
    }

    pub fn draw(&self, canvas: &mut Canvas, ui: &Ui) {
        let scheme = &ui.scheme;
        let window = canvas.area();
        canvas.fill(window, scheme.surface);
        self.draw_top(canvas, ui, window);
        canvas.round(Self::card(window), 18, scheme.container_low, 256);
        self.draw_text(canvas, ui, window);
        let touch = self.hover.touch(Target::ScrollBar);
        self.scroll(window)
            .draw(canvas, ui, Self::bar_area(window), touch);
        self.draw_status(canvas, ui, window);
        if let Some(asking) = &self.asking {
            let (dialog, question) = match asking {
                Asking::Path(dialog, _) => (dialog, Asking::question(false)),
                Asking::Close(dialog) => (dialog, Asking::question(true)),
            };
            dialog.draw(canvas, ui, window, &question);
        }
    }

    fn draw_top(&self, canvas: &mut Canvas, ui: &Ui, window: Area) {
        let scheme = &ui.scheme;
        let icon = Area::new(18, 8, 24, 36);
        canvas.icon(icon, 22, Icon::NOTES, scheme.primary);
        let (chip, color, on) = if self.buffer.is_changed {
            (
                "Not saved",
                scheme.tertiary_container,
                scheme.on_tertiary_container,
            )
        } else if self.path.is_empty() {
            ("New", scheme.container_high, scheme.on_surface_quiet)
        } else {
            ("Saved", scheme.container_high, scheme.on_surface_quiet)
        };
        let chip_width = text::width(Style::SMALL, chip) + 20;
        let buttons = self.button_area(window, Target::Copy).x;
        let room = buttons - 52 - chip_width - 20;
        let name_width = text::width(Style::HEADING, self.name()).min(room);
        let place = Area::new(52, 8, name_width, 36);
        canvas.write_left(place, Style::HEADING, self.name(), scheme.on_surface);
        let pill = Area::new(52 + name_width + 12, 15, chip_width, 22);
        canvas.round(pill, 11, color, 256);
        canvas.write_in(pill, Style::SMALL, chip, on);
        for (target, icon) in [
            (Target::Copy, Icon::COPY),
            (Target::Paste, Icon::CONTENT_PASTE),
        ] {
            let mut button = IconButton::new(icon);
            button.touch = self.hover.touch(target);
            button.is_off = target == Target::Copy && self.buffer.marked().is_none();
            button.draw(canvas, ui, self.button_area(window, target));
        }
        self.save_button()
            .draw(canvas, ui, self.button_area(window, Target::Save));
    }

    fn draw_text(&self, canvas: &mut Canvas, ui: &Ui, window: Area) {
        let scheme = &ui.scheme;
        let card = Self::card(window);
        let area = self.text_area(window);
        let (_, height) = cell();
        let buffer = &self.buffer;
        let marked = buffer.marked();
        let columns = self.columns(window);
        let clip = canvas.clip;
        let inside = clip.overlap(&card.inside(4));
        let lines = buffer.lines.iter().enumerate().skip(buffer.first.0);
        // The last one can be cut off, to show that there is more.
        let shown = (area.height / LINE).max(0) as usize + 1;
        for (number, line) in lines.take(shown) {
            let y = area.y + (number - buffer.first.0) as i32 * LINE;
            canvas.clip = inside;
            let is_current = number == buffer.cursor.0;
            if is_current {
                let band = Area::new(card.x + 6, y, card.width - 12 - BAR, LINE);
                canvas.round(band, 8, scheme.container_high, 256);
            }
            let digits = format!("{}", number + 1);
            let strength = if is_current { 256 } else { 150 };
            let x = area.x - 14 - text::width(Style::CODE, &digits);
            let top = y + (LINE - height) / 2;
            let quiet = scheme.on_surface_quiet;
            canvas.write_faded(x, top, Style::CODE, &digits, quiet, strength);
            canvas.clip = inside.overlap(&Area::new(area.x, card.y, area.width, card.height));
            let start = buffer.first.1;
            let text = visible(line, start, columns);
            // One further than the line, to show that its end is marked too.
            if let Some((from, to)) = marked
                && from.0 <= number
                && number <= to.0
            {
                let first = if number == from.0 { from.1 } else { 0 };
                let end = if number == to.0 { to.1 } else { line.len() + 1 };
                let first = first.max(start).min(start + columns);
                let end = end.max(first).min(start + columns + 1);
                let color = scheme.primary_container;
                let marked = first - start..end - start;
                let mut last = Area::new(area.x, y, 0, LINE);
                let mut mark = |left: i32, right: i32| {
                    if last.right() == area.x + left {
                        last.width += right - left;
                    } else {
                        canvas.round(last, 4, color, 256);
                        last = Area::new(area.x + left, y, right - left, LINE);
                    }
                };
                // Characters next to each other can be far apart, if some of them go
                // from right to left.
                text::places(Style::CODE, &text, &mut |place, left, right, _| {
                    if marked.contains(&place) {
                        mark(left, right);
                    }
                });
                if end > line.len() {
                    let behind = text::width(Style::CODE, &text);
                    mark(behind, behind + cell().0);
                }
                canvas.round(last, 4, color, 256);
            }
            canvas.write(area.x, top, Style::CODE, &text, scheme.on_surface);
            if is_current && buffer.cursor.1 >= start {
                let place = buffer.cursor.1.min(start + columns + 1);
                let x = area.x + text::cursor(Style::CODE, &text, place - start) - 1;
                let cursor = Area::new(x, y + 1, 2, LINE - 2);
                canvas.clip = inside;
                canvas.round(cursor, 1, scheme.primary, 256);
            }
        }
        canvas.clip = clip;
    }

    fn draw_status(&self, canvas: &mut Canvas, ui: &Ui, window: Area) {
        let scheme = &ui.scheme;
        let style = Style::SMALL;
        let quiet = scheme.on_surface_quiet;
        let y = window.height - STATUS + 2;
        let count = self.buffer.lines.len();
        let lines = format!("{count} {}", if count == 1 { "line" } else { "lines" });
        let width = text::width(style, &lines);
        let place = Area::new(window.width - 20 - width, y, width, STATUS - 4);
        canvas.write_left(place, style, &lines, quiet);
        let (line, column) = (self.buffer.cursor.0 + 1, self.buffer.cursor.1 + 1);
        let place_text = format!("Line {line}, column {column}");
        let left = if self.message.is_empty() {
            &place_text
        } else {
            &self.message
        };
        let room = window.width - 60 - width;
        canvas.write_left(Area::new(20, y, room, STATUS - 4), style, left, quiet);
    }
}

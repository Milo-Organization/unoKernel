//! The page where someone says what is printed on the keys.

use super::pages::section;
use super::view::{Target, View};
use alloc::format;
use alloc::string::String;
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::widgets::{GROUP_GAP, Row, Ui, group_corners};

const CARD: i32 = 76;
/// The two chosen layouts, next to each other.
const SLOT: i32 = 60;
const SLOTS: i32 = CARD + 12 + super::pages::SECTION;
/// Where the list starts, from the top of the page.
pub const LIST: i32 = SLOTS + SLOT + 12;
pub const ROW: i32 = 48;
/// How much typed text is kept to try the keys with.
pub const MOST_TRIED: usize = 40;

pub fn row_area(list: Area, row: usize) -> Area {
    let y = list.y + row as i32 * (ROW + 2);
    Area::new(list.x, y, list.width, ROW)
}

pub fn slot_area(window: Area, is_second: bool) -> Area {
    let body = View::body(window);
    let width = (body.width - GROUP_GAP) / 2;
    let x = if is_second { width + GROUP_GAP } else { 0 };
    Area::new(body.x + x, body.y + SLOTS, width, SLOT)
}

/// The list for the second layout starts with a row for none.
pub fn rows(view: &View) -> usize {
    view.model.layouts.len() + usize::from(view.is_second)
}

/// The number of the layout in a row.
pub fn layout_in(view: &View, row: usize) -> Option<usize> {
    row.checked_sub(usize::from(view.is_second))
}

/// The row of the layout that is chosen now.
pub fn chosen_row(view: &View) -> usize {
    let chosen = view.model.chosen_layouts;
    if view.is_second {
        chosen.second.map_or(0, |second| second + 1)
    } else {
        chosen.first
    }
}

pub fn draw(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let scheme = &ui.scheme;
    let name_of = |number: usize| view.model.layouts.get(number).map_or("", String::as_str);
    let chosen = view.model.chosen_layouts;
    let window = canvas.area();
    let body = View::body(window);
    let card = Area::new(body.x, body.y, body.width, CARD);
    let mut row = Row::new("Type something to try it");
    row.icon = Some((Icon::KEYBOARD, scheme.primary, scheme.on_primary));
    let switching = format!(
        "Windows+Space switches. Now: {}",
        name_of(view.model.layout)
    );
    row.subtitle = if view.is_unsaved {
        "There is no disk to keep this on. It counts until the device restarts."
    } else if view.tried.is_empty() && chosen.is_several {
        &switching
    } else if view.tried.is_empty() {
        "Accents wait for the letter after them."
    } else {
        &view.tried
    };
    row.draw(canvas, ui, card, group_corners(0, 1));

    let title = "What is printed on the keys";
    section(canvas, ui, body.x, card.bottom() + 12, title);
    let (list, scroll) = view.list(window);
    let count = scroll.shown.min(scroll.total - scroll.first);
    for (is_second, title) in [(false, "First layout"), (true, "Second layout")] {
        let mut slot = Row::new(title);
        slot.subtitle = match chosen.second {
            _ if !is_second => name_of(chosen.first),
            Some(second) => name_of(second),
            None => "None",
        };
        slot.is_chosen = view.is_second == is_second;
        slot.touch = view.hover.touch(Target::Slot(is_second));
        slot.draw(
            canvas,
            ui,
            slot_area(window, is_second),
            group_corners(0, 1),
        );
    }
    for place in 0..count {
        let number = scroll.first + place;
        let name = layout_in(view, number).map_or("None", name_of);
        let is_chosen = chosen_row(view) == number;
        let area = row_area(list, place);
        let mut row = Row::new(name);
        row.is_chosen = is_chosen;
        row.touch = view.hover.touch(Target::Layout(number));
        row.end = 24;
        let end = row.draw(canvas, ui, area, group_corners(place, count));
        if is_chosen {
            canvas.icon(end, 20, Icon::CHECK, scheme.on_secondary_container);
        }
    }
}

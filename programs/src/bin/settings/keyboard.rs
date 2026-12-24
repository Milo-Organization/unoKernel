//! The page where someone says what is printed on the keys.

use super::pages::section;
use super::view::{Target, View};
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::widgets::{Row, Ui, group_corners};

const CARD: i32 = 76;
/// Where the list starts, from the top of the page.
pub const LIST: i32 = CARD + 12 + super::pages::SECTION;
pub const ROW: i32 = 48;
/// How much typed text is kept to try the keys with.
pub const MOST_TRIED: usize = 40;

pub fn row_area(list: Area, row: usize) -> Area {
    let y = list.y + row as i32 * (ROW + 2);
    Area::new(list.x, y, list.width, ROW)
}

pub fn draw(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let scheme = &ui.scheme;
    let window = canvas.area();
    let body = View::body(window);
    let card = Area::new(body.x, body.y, body.width, CARD);
    let mut row = Row::new("Type something to try it");
    row.icon = Some((Icon::KEYBOARD, scheme.primary, scheme.on_primary));
    row.subtitle = if view.is_unsaved {
        "There is no disk to keep this on. It counts until the device restarts."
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
    let names = view.model.layouts.iter().enumerate().skip(scroll.first);
    for (place, (number, name)) in names.take(count).enumerate() {
        let is_chosen = view.model.layout == number;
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

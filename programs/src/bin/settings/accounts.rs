//! The page about the people who use the device, and root.

use super::pages::{SECTION, section};
use super::view::{Target, View};
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::shapes::Shape;
use uno::users::account;
use uno::widgets::{Button, IconButton, Kind, Row, Ui, group_corners};

const CARD: i32 = 68;
const ADD: i32 = 36;
/// Where the list starts, from the top of the page.
pub const LIST: i32 = SECTION + CARD + 16 + ADD + 8;
pub const ROW: i32 = 60;
const ROUND: i32 = 36;
/// The buttons next to someone, with what they do.
const BUTTONS: [(Icon, u64); 3] = [
    (Icon::EDIT, account::RENAME),
    (Icon::LOCK, account::SET_PASSWORD),
    (Icon::DELETE, account::REMOVE),
];

fn row_area(list: Area, row: usize) -> Area {
    let y = list.y + row as i32 * (ROW + 2);
    Area::new(list.x, y, list.width, ROW)
}

fn button_area(row: Area, place: usize) -> Area {
    let from_right = (BUTTONS.len() - place) as i32 * (ROUND + 4) - 4;
    let y = row.y + (ROW - ROUND) / 2;
    Area::new(row.right() - 16 - from_right, y, ROUND, ROUND)
}

fn root_button(view: &View) -> Button<'static> {
    let has_password = view.model.accounts.first().is_some_and(|root| root.is_safe);
    Button::new(if has_password { "Change" } else { "Set" }, Kind::Tonal)
}

fn root_area(view: &View, window: Area) -> Area {
    let body = View::body(window);
    let width = root_button(view).width();
    let y = body.y + SECTION + (CARD - ADD) / 2;
    Area::new(body.right() - 20 - width, y, width, ADD)
}

fn add_button() -> Button<'static> {
    let mut button = Button::new("Add user", Kind::Filled);
    button.icon = Some(Icon::ADD);
    button
}

fn add_area(window: Area) -> Area {
    let body = View::body(window);
    let width = add_button().width();
    let y = body.y + SECTION + CARD + 16;
    Area::new(body.right() - width, y, width, ADD)
}

/// What is under the pointer.
pub fn target(view: &View, window: Area, x: i32, y: i32) -> Option<Target> {
    if root_area(view, window).contains(x, y) {
        return Some(Target::Account(account::SET_PASSWORD, 0));
    }
    if add_area(window).contains(x, y) {
        return Some(Target::AddUser);
    }
    let (list, scroll) = view.list(window);
    let shown = view.model.accounts.iter().skip(1 + scroll.first);
    for (row, person) in shown.take(scroll.shown).enumerate() {
        let area = row_area(list, row);
        for (place, &(_, how)) in BUTTONS.iter().enumerate() {
            // Whoever sits here has to stay.
            let is_off = how == account::REMOVE && person.is_me;
            if !is_off && button_area(area, place).contains(x, y) {
                return Some(Target::Account(how, person.number));
            }
        }
    }
    None
}

pub fn draw(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let scheme = &ui.scheme;
    let window = canvas.area();
    let body = View::body(window);
    section(canvas, ui, body.x, body.y, "Root");
    let is_safe = view.model.accounts.first().is_some_and(|root| root.is_safe);
    let mut row = Row::new("Password for sudo");
    row.icon = Some((Icon::LOCK, scheme.primary, scheme.on_primary));
    row.subtitle = if is_safe {
        "Programs only get root with this password."
    } else {
        "None. Anyone who sits here can give a program root."
    };
    let end = root_area(view, window);
    row.end = end.width + 4;
    let card = Area::new(body.x, body.y + SECTION, body.width, CARD);
    row.draw(canvas, ui, card, group_corners(0, 1));
    let mut button = root_button(view);
    button.touch = view.hover.touch(Target::Account(account::SET_PASSWORD, 0));
    button.draw(canvas, ui, end);

    let add = add_area(window);
    section(canvas, ui, body.x, add.y + (ADD - 20) / 2, "Users");
    let mut button = add_button();
    button.touch = view.hover.touch(Target::AddUser);
    button.draw(canvas, ui, add);

    let (list, scroll) = view.list(window);
    let count = scroll.shown.min(scroll.total - scroll.first);
    let shown = view.model.accounts.iter().skip(1 + scroll.first);
    for (place, person) in shown.take(count).enumerate() {
        let mut row = Row::new(&person.name);
        let (color, on) = scheme.accent(usize::from(person.number));
        row.icon = Some((Icon::PERSON_FILL, color, on));
        row.shape = Shape::Cookie(8);
        row.subtitle = match (person.is_me, person.is_safe) {
            (true, true) => "You, with a password",
            (true, false) => "You, without a password",
            (false, true) => "With a password",
            (false, false) => "Without a password",
        };
        row.end = BUTTONS.len() as i32 * (ROUND + 4) - 4;
        let area = row_area(list, place);
        row.draw(canvas, ui, area, group_corners(place, count));
        for (place, &(icon, how)) in BUTTONS.iter().enumerate() {
            let mut button = IconButton::new(icon);
            button.is_off = how == account::REMOVE && person.is_me;
            button.touch = view.hover.touch(Target::Account(how, person.number));
            button.draw(canvas, ui, button_area(area, place));
        }
    }
}

//! The page where someone decides what single programs may do. It starts with a
//! list, and a click opens one of them.

use super::pages::section;
use super::view::{Target, View};
use alloc::string::String;
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::text::Style;
use uno::users::limits;
use uno::widgets::{
    Button, GROUP_GAP, Kind, Row, SWITCH_HEIGHT, SWITCH_WIDTH, Ui, group_corners, wrapped,
};

/// Where the list starts, from the top of the page.
pub const LIST: i32 = super::pages::SECTION;
pub const ROW: i32 = 52;
const SWITCH_ROW: i32 = 64;
const TOP: i32 = 52;
/// What can be taken from a program, with its icon and what that means.
pub const SWITCHES: [(u32, Icon, &str, &str); 4] = [
    (
        limits::NETWORK,
        Icon::WIFI,
        "Network",
        "Reach other devices and the internet",
    ),
    (
        limits::SOUND,
        Icon::VOLUME_UP,
        "Sound",
        "Play something, and change how loud it is",
    ),
    (
        limits::FILES,
        Icon::FOLDER,
        "Your files",
        "Use the folders of people, USB sticks and SD cards",
    ),
    (
        limits::SUDO,
        Icon::LOCK,
        "Sudo",
        "Ask you if it may do everything",
    ),
];

fn row_area(list: Area, row: usize) -> Area {
    let y = list.y + row as i32 * (ROW + 2);
    Area::new(list.x, y, list.width, ROW)
}

fn back_button() -> Button<'static> {
    let mut button = Button::new("All programs", Kind::Tonal);
    button.icon = Some(Icon::ARROW_BACK);
    button
}

fn back_area(body: Area) -> Area {
    Area::new(body.x, body.y, back_button().width(), 36)
}

fn switch_area(body: Area, place: usize) -> Area {
    let top = body.y + TOP + super::pages::SECTION;
    let y = top + place as i32 * (SWITCH_ROW + GROUP_GAP);
    Area::new(body.x, y, body.width, SWITCH_ROW)
}

/// What is under the pointer.
pub fn target(view: &View, window: Area, x: i32, y: i32) -> Option<Target> {
    let body = View::body(window);
    if view.program().is_some() {
        if back_area(body).contains(x, y) {
            return Some(Target::Back);
        }
        let mut places = 0..SWITCHES.len();
        let place = places.find(|&place| switch_area(body, place).contains(x, y));
        return place.map(Target::Limit);
    }
    let (list, scroll) = view.list(window);
    let shown = scroll.shown.min(scroll.total - scroll.first);
    (0..shown)
        .find(|&row| row_area(list, row).contains(x, y))
        .map(|row| Target::Program(scroll.first + row))
}

/// Says in a few words what a program may not do.
fn describe(what: u32) -> String {
    if what == 0 {
        return String::new();
    }
    let mut text = String::from("Without ");
    let mut taken = SWITCHES.iter().filter(|(bit, ..)| what & bit != 0);
    if let Some((_, _, name, _)) = taken.next() {
        text.push_str(&name.to_lowercase());
    }
    for (_, _, name, _) in taken {
        text.push_str(", ");
        text.push_str(&name.to_lowercase());
    }
    text
}

pub fn draw(canvas: &mut Canvas, ui: &Ui, view: &View) {
    match view.program() {
        Some(_) => draw_one(canvas, ui, view),
        None => draw_all(canvas, ui, view),
    }
}

fn draw_all(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let scheme = &ui.scheme;
    let window = canvas.area();
    let body = View::body(window);
    section(canvas, ui, body.x, body.y, "What they may do");
    let (list, scroll) = view.list(window);
    let count = scroll.shown.min(scroll.total - scroll.first);
    let shown = view.model.programs.iter().enumerate().skip(scroll.first);
    for (place, (number, program)) in shown.take(count).enumerate() {
        let text = describe(program.limits);
        let mut row = Row::new(&program.name);
        row.icon = Some(if program.limits == 0 {
            (
                Icon::APPS,
                scheme.secondary_container,
                scheme.on_secondary_container,
            )
        } else {
            (Icon::LOCK, scheme.primary, scheme.on_primary)
        });
        row.subtitle = match (&*text, program.is_added) {
            ("", true) => "Did not come with the system",
            (text, _) => text,
        };
        row.touch = view.hover.touch(Target::Program(number));
        row.end = 24;
        let end = row.draw(
            canvas,
            ui,
            row_area(list, place),
            group_corners(place, count),
        );
        canvas.icon(end, 20, Icon::CHEVRON_RIGHT, scheme.on_surface_quiet);
    }
}

fn draw_one(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let Some(program) = view.program() else {
        return;
    };
    let scheme = &ui.scheme;
    let body = View::body(canvas.area());
    let mut back = back_button();
    back.touch = view.hover.touch(Target::Back);
    back.draw(canvas, ui, back_area(body));
    section(canvas, ui, body.x, body.y + TOP, &program.path);
    for (place, &(_, icon, title, text)) in SWITCHES.iter().enumerate() {
        let touch = view.hover.touch(Target::Limit(place));
        let (color, on) = scheme.accent(place);
        let mut row = Row::new(title);
        row.icon = Some((icon, color, on));
        row.subtitle = text;
        row.touch = touch;
        row.end = SWITCH_WIDTH;
        let area = switch_area(body, place);
        let end = row.draw(canvas, ui, area, group_corners(place, SWITCHES.len()));
        let spot = Area::new(end.x, end.y + (end.height - SWITCH_HEIGHT) / 2, 0, 0);
        ui.switch(canvas, spot, view.switches[place].value(), touch);
    }
    let note = "Programs that it starts have the same limits. If you let it have root, it may do \
                everything anyway.";
    let style = Style::SMALL;
    let mut y = switch_area(body, SWITCHES.len() - 1).bottom() + 12;
    for line in wrapped(style, note, body.width - 32).take(3) {
        let place = Area::new(body.x + 16, y, body.width - 32, style.line_height());
        canvas.write_left(place, style, line, scheme.on_surface_quiet);
        y += style.line_height();
    }
}

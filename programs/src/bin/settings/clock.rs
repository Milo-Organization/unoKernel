//! The page where the time gets set. The device does not know its time zone, so
//! someone says how far its clock is off.

use super::pages::{SECTION, section};
use super::view::{Target, View};
use alloc::format;
use uno::calendar::Date;
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::text::{Font, Style};
use uno::widgets::{Button, GROUP_GAP, Kind, Row, Touch, Ui, group_corners};

/// The most that the clock can be moved, in minutes.
pub const MOST_SHIFT: i32 = uno::abi::MOST_CLOCK_SHIFT;
/// What the minus and plus buttons change, in minutes, row by row.
const STEPS: [i32; 2] = [60, 1];
const ROW: i32 = 60;
const ROUND: i32 = 36;

fn card_area(body: Area) -> Area {
    let height = if body.height < 400 { 88 } else { 148 };
    Area::new(body.x, body.y, body.width, height)
}

/// The rows for hours, minutes and the clock of the device.
fn row_area(body: Area, place: i32) -> Area {
    let top = card_area(body).bottom() + 12 + SECTION;
    Area::new(body.x, top + place * (ROW + GROUP_GAP), body.width, ROW)
}

/// The button that changes the time by so many minutes.
pub fn step_area(window: Area, minutes: i32) -> Area {
    let row = row_area(View::body(window), i32::from(minutes.abs() != 60));
    let from_right = if minutes > 0 { 0 } else { ROUND + 12 };
    Area::new(
        row.right() - 16 - ROUND - from_right,
        row.y + (ROW - ROUND) / 2,
        ROUND,
        ROUND,
    )
}

fn reset_button() -> Button<'static> {
    Button::new("Reset", Kind::Tonal)
}

pub fn reset_area(window: Area) -> Area {
    let row = row_area(View::body(window), 2);
    let width = reset_button().width();
    Area::new(row.right() - 16 - width, row.y + (ROW - 36) / 2, width, 36)
}

/// Whether the clock can still move this way.
fn can_step(shift: i32, minutes: i32) -> bool {
    (-MOST_SHIFT..=MOST_SHIFT).contains(&shift.saturating_add(minutes))
}

/// What is under the pointer.
pub fn target(view: &View, window: Area, x: i32, y: i32) -> Option<Target> {
    if !matches!(view.model.clock, Some(Ok(_))) {
        return None;
    }
    let shift = view.model.shift;
    for minutes in STEPS.into_iter().flat_map(|step| [-step, step]) {
        if step_area(window, minutes).contains(x, y) {
            return can_step(shift, minutes).then_some(Target::Step(minutes));
        }
    }
    (shift != 0 && reset_area(window).contains(x, y)).then_some(Target::Reset)
}

fn long_date(date: &Date) -> alloc::string::String {
    const DAYS: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    format!(
        "{}, {} {} {}",
        DAYS[usize::from(date.weekday % 7)],
        date.day,
        MONTHS[usize::from(date.month.clamp(1, 12) - 1)],
        date.year
    )
}

/// A round button with a minus or a plus.
fn round_button(
    canvas: &mut Canvas,
    ui: &Ui,
    area: Area,
    is_plus: bool,
    touch: Touch,
    is_off: bool,
) {
    let scheme = &ui.scheme;
    let (mut color, mut on) = (scheme.secondary_container, scheme.on_secondary_container);
    if is_off {
        (color, on) = (scheme.container_high, scheme.outline);
    }
    let body = if touch == Touch::Pressed {
        area.inside(1)
    } else {
        area
    };
    let radius = if touch == Touch::Pressed {
        12
    } else {
        ROUND / 2
    };
    canvas.round(body, radius, ui.touched(color, on, touch), 256);
    let (x, y) = (area.x + area.width / 2, area.y + area.height / 2);
    canvas.round(Area::new(x - 7, y - 1, 14, 2), 1, on, 256);
    if is_plus {
        canvas.round(Area::new(x - 1, y - 7, 2, 14), 1, on, 256);
    }
}

pub fn draw(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let scheme = &ui.scheme;
    let window = canvas.area();
    let body = View::body(window);
    let time = match &view.model.clock {
        Some(Ok(time)) => *time,
        Some(Err(error)) => {
            ui.empty(canvas, body, Icon::SCHEDULE, "No clock", error);
            return;
        }
        None => return,
    };
    let shift = view.model.shift;
    let date = Date::from_seconds(time);
    let card = card_area(body);
    canvas.round(card, 28, scheme.container, 256);
    let large = if card.height < 100 {
        Style::TITLE_LARGE
    } else {
        Style::new(Font::Bold, 72)
    };
    let small = Style::HEADING;
    let height = large.line_height() + small.line_height();
    let y = card.y + (card.height - height) / 2;
    let clock = format!("{:02}:{:02}", date.hour, date.minute);
    let place = Area::new(card.x, y, card.width, large.line_height());
    canvas.write_in(place, large, &clock, scheme.primary);
    let place = Area::new(card.x, place.bottom(), card.width, small.line_height());
    canvas.write_in(place, small, &long_date(&date), scheme.on_surface_quiet);

    section(canvas, ui, body.x, card.bottom() + 12, "Set the time");
    for (place, (title, step)) in [("Hours", STEPS[0]), ("Minutes", STEPS[1])]
        .into_iter()
        .enumerate()
    {
        let mut row = Row::new(title);
        row.end = 2 * ROUND + 12;
        let area = row_area(body, place as i32);
        row.draw(canvas, ui, area, group_corners(place, 3));
        for minutes in [-step, step] {
            let touch = view.hover.touch(Target::Step(minutes));
            let area = step_area(window, minutes);
            let is_off = !can_step(shift, minutes);
            round_button(canvas, ui, area, minutes > 0, touch, is_off);
        }
    }
    let device = Date::from_seconds(time.saturating_add_signed(-i64::from(shift) * 60));
    let device = format!(
        "{}-{:02}-{:02}  {:02}:{:02}",
        device.year, device.month, device.day, device.hour, device.minute
    );
    let mut row = Row::new("Clock of the device");
    row.subtitle = &device;
    row.end = reset_area(window).width;
    row.draw(canvas, ui, row_area(body, 2), group_corners(2, 3));
    let mut reset = reset_button();
    reset.is_off = shift == 0;
    reset.touch = view.hover.touch(Target::Reset);
    reset.draw(canvas, ui, reset_area(window));

    let note = if view.is_unsaved {
        "There is no disk to keep this on. It counts until the device restarts."
    } else {
        "This device does not know its time zone. Set the clock once, and again when summer time \
         starts or ends."
    };
    let style = Style::SMALL;
    let mut y = row_area(body, 2).bottom() + 12;
    for line in uno::widgets::wrapped(style, note, body.width - 32).take(3) {
        let place = Area::new(body.x + 16, y, body.width - 32, style.line_height());
        canvas.write_left(place, style, line, scheme.on_surface_quiet);
        y += style.line_height();
    }
}

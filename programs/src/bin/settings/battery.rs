//! The page for the battery: how full it was in the last day, when the device saves
//! power, how well the battery still is, and which programs have worked the most.

use super::device::duration;
use super::pages::{SECTION, card, section};
use super::view::{Eater, Model, Target, View};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use uno::drawing::{Area, Canvas, mix};
use uno::icons::Icon;
use uno::outline::{self, Step};
use uno::shapes::Shape;
use uno::status_icons::BatteryPill;
use uno::system::{BatteryInfo, PowerInfo, PowerSample};
use uno::text::Style;
use uno::widgets::{
    GROUP_GAP, Row, SWITCH_HEIGHT, SWITCH_WIDTH, Scroll, Ui, group_corners, segment_area,
    value_width,
};

/// What someone can choose for when saving starts by itself, in percent.
pub const BELOW: [u8; 5] = [0, 10, 20, 30, 50];
const BELOW_NAMES: [&str; BELOW.len()] = ["Never", "10 %", "20 %", "30 %", "50 %"];

/// How far one line of the wheel goes.
const LINE: i32 = 24;
const HERO: i32 = 112;
const CHART: i32 = 164;
const ROW: i32 = 60;
const SPACE: i32 = 14;

/// Where everything is, without the scrolling.
struct Places {
    hero: Area,
    chart: Option<Area>,
    saver: Area,
    below: Option<Area>,
    /// The first of the rows about each battery, two for each.
    details: Area,
    /// The first of the rows about programs.
    eaters: Area,
    bottom: i32,
}

fn places(model: &Model, body: Area) -> Places {
    let mut y = body.y;
    let mut next = |height: i32, before: i32| {
        let area = Area::new(body.x, y + before, body.width, height);
        y = area.bottom();
        area
    };
    let has_battery = model.has_battery();
    let hero = next(HERO, 0);
    let chart = has_battery.then(|| next(CHART, SPACE + SECTION));
    let saver = next(ROW, SPACE + SECTION);
    let below = has_battery.then(|| next(ROW, GROUP_GAP));
    let rows = |count: usize| (count as i32 * (ROW + GROUP_GAP) - GROUP_GAP).max(0);
    let title = |count: usize| if count == 0 { 0 } else { SPACE + SECTION };
    let count = model.batteries.len() * 2;
    let details = next(rows(count), title(count));
    let count = model.eaters.len();
    let eaters = next(rows(count), title(count));
    Places {
        hero,
        chart,
        saver,
        below,
        details,
        eaters,
        bottom: y,
    }
}

fn row(group: Area, place: usize) -> Area {
    let y = group.y + place as i32 * (ROW + GROUP_GAP);
    Area::new(group.x, y, group.width, ROW)
}

/// How many lines there are, how many fit, and which one is the first.
pub fn scroll(view: &View, body: Area) -> Scroll {
    let height = places(&view.model, body).bottom - body.y;
    let total = (height + LINE - 1) / LINE;
    let shown = (body.height / LINE).max(1);
    let last = (total - shown).max(0) as usize;
    Scroll {
        total: total as usize,
        shown: shown as usize,
        first: view.first.min(last),
    }
}

/// The page as if it was as high as everything on it.
fn moved_body(view: &View, window: Area) -> Area {
    let body = View::body(window);
    body.moved(0, -(scroll(view, body).first as i32 * LINE))
}

/// The part of the row that has the choices.
fn choices_area(row: Area) -> Area {
    let width = (row.width / 2).clamp(200, 320);
    Area::new(row.right() - 16 - width, row.y + (ROW - 34) / 2, width, 34)
}

pub fn target(view: &View, window: Area, x: i32, y: i32) -> Option<Target> {
    if !View::body(window).contains(x, y) {
        return None;
    }
    let places = places(&view.model, moved_body(view, window));
    if places.saver.contains(x, y) {
        return Some(Target::Saver);
    }
    let choices = choices_area(places.below?);
    (0..BELOW.len())
        .find(|&place| segment_area(choices, BELOW.len(), place).contains(x, y))
        .map(Target::SaverBelow)
}

/// Milliwatts as watts, or milliwatt hours as watt hours.
fn with_point(number: u32) -> String {
    format!("{}.{}", number / 1000, number % 1000 / 100)
}

/// What the battery does now, in one line.
fn doing(model: &Model) -> String {
    let (state, percent, minutes) = model.power;
    let is = |what: u32| state & what != 0;
    let time = duration(minutes.into());
    if is(PowerInfo::CHARGING) {
        if minutes > 0 {
            format!("Charging, full in {time}")
        } else {
            "Charging".into()
        }
    } else if is(PowerInfo::DISCHARGING) {
        if minutes > 0 {
            format!("About {time} left")
        } else {
            "In use".into()
        }
    } else if percent >= 95 {
        "Full".into()
    } else {
        "Plugged in, not charging".into()
    }
}

pub fn draw(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let window = canvas.area();
    let body = View::body(window);
    let clip = canvas.clip;
    canvas.clip = clip.overlap(&Area::new(
        body.x,
        body.y,
        body.width,
        window.bottom() - body.y,
    ));
    let places = places(&view.model, moved_body(view, window));
    draw_hero(canvas, ui, &view.model, places.hero);
    if let Some(area) = places.chart {
        section(canvas, ui, area.x, area.y - SECTION, "The last day");
        draw_chart(canvas, ui, &view.model.history, area);
    }
    draw_saver(canvas, ui, view, &places);
    if !view.model.batteries.is_empty() {
        let y = places.details.y - SECTION;
        section(canvas, ui, body.x, y, "How the battery is");
        for (place, battery) in view.model.batteries.iter().enumerate() {
            draw_details(
                canvas,
                ui,
                battery,
                places.details,
                place,
                view.model.batteries.len(),
            );
        }
    }
    if !view.model.eaters.is_empty() {
        let title = "What has worked the most since it started";
        section(canvas, ui, body.x, places.eaters.y - SECTION, title);
        draw_eaters(canvas, ui, &view.model.eaters, places.eaters);
    }
    canvas.clip = clip;
}

fn draw_hero(canvas: &mut Canvas, ui: &Ui, model: &Model, area: Area) {
    let (state, percent, _) = model.power;
    let is = |what: u32| state & what != 0;
    if !model.has_battery() {
        let title = ("No battery", Style::TITLE_LARGE);
        let lines = ["This device always needs its cable", ""];
        let shape = Shape::Cookie(10);
        card(
            canvas,
            ui,
            area,
            shape,
            (Icon::BATTERY, None),
            title,
            lines,
            0,
        );
        return;
    }
    let pill = BatteryPill {
        percent: percent.min(100) as u8,
        is_charging: is(PowerInfo::CHARGING),
        shows_number: false,
    };
    let (width, height) = pill.size(38);
    let rate: u32 = model.batteries.iter().map(|battery| battery.rate).sum();
    let rate = match (rate, is(PowerInfo::CHARGING), is(PowerInfo::DISCHARGING)) {
        (0, ..) => String::new(),
        (_, true, _) => format!("Takes {} watts", with_point(rate)),
        (_, _, true) => format!("Uses {} watts", with_point(rate)),
        _ => String::new(),
    };
    let icon = if is(PowerInfo::CHARGING) {
        Icon::BATTERY_CHARGING
    } else {
        Icon::BATTERY
    };
    let title = format!("{percent} %");
    let title = (title.as_str(), Style::TITLE_LARGE);
    let (shape, lines) = (Shape::Cookie(10), [&*doing(model), &rate]);
    card(
        canvas,
        ui,
        area,
        shape,
        (icon, None),
        title,
        lines,
        width + 20,
    );
    let place = (
        area.right() - 28 - width,
        area.y + (area.height - height) / 2,
    );
    let color = ui.scheme.on_surface;
    canvas.battery_pill(place.0, place.1, height, &pill, color, 256);
}

/// The hours that the picture shows, so that a short time is not just a dot.
fn hours_for(samples: usize) -> u32 {
    let minutes = samples as u32 * PowerSample::MINUTES;
    [1, 3, 6, 12]
        .into_iter()
        .find(|hours| minutes <= hours * 60)
        .unwrap_or(24)
}

fn draw_chart(canvas: &mut Canvas, ui: &Ui, samples: &[PowerSample], area: Area) {
    let scheme = &ui.scheme;
    canvas.round(area, 24, scheme.container, 256);
    let plot = Area::new(area.x + 20, area.y + 18, area.width - 78, area.height - 52);
    let height_of = |percent: i32| plot.bottom() - plot.height * percent / 100;
    let line = mix(scheme.container, scheme.outline, 90);
    for percent in [0, 50, 100] {
        let y = height_of(percent);
        canvas.fill(Area::new(plot.x, y, plot.width, 1), line);
        let place = Area::new(plot.right() + 10, y - 9, 44, 18);
        let text = format!("{percent} %");
        canvas.write_left(place, Style::SMALL, &text, scheme.on_surface_quiet);
    }
    let hours = hours_for(samples.len());
    let names = [
        format!("{hours} h ago"),
        format!("{} h", hours / 2),
        "Now".into(),
    ];
    let names = names
        .iter()
        .enumerate()
        .filter(|&(place, _)| place != 1 || hours > 1);
    for (place, name) in names {
        let x = plot.x + plot.width * place as i32 / 2;
        let width = uno::text::width(Style::SMALL, name);
        let x = x - width * place as i32 / 2;
        let y = plot.bottom() + 10;
        canvas.write(x, y, Style::SMALL, name, scheme.on_surface_quiet);
    }
    let Some(last) = samples.len().checked_sub(1) else {
        return;
    };
    let most = (hours * 60 / PowerSample::MINUTES) as i64;
    // In 1/64 pixels, like all outlines.
    let x_of = |place: usize| {
        let back = (last - place) as i64;
        plot.right() * 64 - (i64::from(plot.width) * 64 * back / most) as i32
    };
    let y_of = |sample: &PowerSample| {
        plot.bottom() * 64 - plot.height * 64 * i32::from(sample.percent.min(100)) / 100
    };
    // Where the charger was there.
    let mut start = None;
    for place in 0..=samples.len() {
        let is_there = samples
            .get(place)
            .is_some_and(|sample| sample.is_plugged_in != 0);
        match (start, is_there) {
            (None, true) => start = Some(place),
            (Some(from), false) => {
                let (left, right) = (x_of(from) / 64, x_of(place.min(last)) / 64);
                let band = Area::new(left, plot.y, (right - left).max(2), plot.height);
                canvas.shade(band, scheme.tertiary, 40);
                start = None;
            }
            _ => {}
        }
    }
    // A picture this wide cannot show more points.
    let step = (samples.len() / 180).max(1);
    let mut points: Vec<(i32, i32)> = samples
        .iter()
        .enumerate()
        .filter(|(place, _)| place % step == 0 || *place == last)
        .map(|(place, sample)| (x_of(place), y_of(sample)))
        .collect();
    if let [(x, y)] = points[..] {
        points.insert(0, (x - 4 * 64, y));
    }
    let (first, end) = (points[0], points[points.len() - 1]);
    let floor = plot.bottom() * 64;
    let above = points.iter().map(|&(x, y)| Step::Line(x, y));
    let below = [Step::Line(end.0, floor), Step::Line(first.0, floor)];
    let shape = [Step::Move(first.0, first.1)]
        .into_iter()
        .chain(above.clone());
    outline::fill(canvas, shape.clone().chain(below), scheme.primary, 70);
    // The line itself, a bit more than two pixels thick.
    let back = points.iter().rev().map(|&(x, y)| Step::Line(x, y + 150));
    outline::fill(canvas, shape.chain(back), scheme.primary, 256);
    canvas.circle(end.0 / 64, end.1 / 64 + 1, 5, scheme.primary, 256);
}

fn draw_saver(canvas: &mut Canvas, ui: &Ui, view: &View, places: &Places) {
    let scheme = &ui.scheme;
    let area = places.saver;
    section(canvas, ui, area.x, area.y - SECTION, "Saving power");
    let is_saving = view.model.power.0 & PowerInfo::SAVING != 0;
    let saver = view.model.saver;
    let mut item = Row::new("Power saver");
    let (color, on) = scheme.accent(2);
    item.icon = Some((Icon::SPEED, color, on));
    item.subtitle = if is_saving && !saver.is_on {
        "On, because the battery is low"
    } else {
        "Slower processors, and less glass and movement"
    };
    item.touch = view.hover.touch(Target::Saver);
    item.end = SWITCH_WIDTH;
    let count = 1 + usize::from(places.below.is_some());
    let end = item.draw(canvas, ui, area, group_corners(0, count));
    let place = Area::new(end.x, end.y + (end.height - SWITCH_HEIGHT) / 2, 0, 0);
    ui.switch(canvas, place, view.saver.value(), item.touch);

    let Some(area) = places.below else {
        return;
    };
    let choices = choices_area(area);
    let mut item = Row::new("Turn on by itself");
    let (color, on) = scheme.accent(3);
    item.icon = Some((Icon::SCHEDULE, color, on));
    item.subtitle = "When there is less than this";
    item.end = choices.width;
    item.draw(canvas, ui, area, group_corners(1, count));
    // Someone may have written another number into the file.
    let chosen = BELOW.iter().position(|&below| below == saver.below);
    let touch = |place| view.hover.touch(Target::SaverBelow(place));
    ui.segments(
        canvas,
        choices,
        &BELOW_NAMES,
        chosen.unwrap_or(usize::MAX),
        touch,
    );
}

fn draw_details(
    canvas: &mut Canvas,
    ui: &Ui,
    battery: &BatteryInfo,
    group: Area,
    place: usize,
    count: usize,
) {
    let unknown = || String::from("Not known");
    let health = match battery.health {
        0 => unknown(),
        health => format!("{health} %"),
    };
    let fits = if battery.new > 0 {
        let (full, new) = (with_point(battery.full), with_point(battery.new));
        format!("{full} of {new} watt hours still fit in there")
    } else {
        "The battery does not say how it was when it was new".into()
    };
    let cycles = match battery.cycles {
        0 => unknown(),
        1 => "Once".into(),
        cycles => format!("{cycles} times"),
    };
    let mut parts: Vec<&str> = [battery.maker(), battery.model(), battery.kind()].into();
    parts.retain(|part| !part.is_empty());
    let mut name = parts.join(" ");
    if battery.voltage > 0 {
        if !name.is_empty() {
            name.push_str(", ");
        }
        name.push_str(&format!("{} volts", with_point(battery.voltage)));
    }
    let rows = [
        (Icon::CHECK, "Health", fits, health),
        (Icon::BATTERY_CHARGING, "Charged", name, cycles),
    ];
    for (line, (icon, title, subtitle, value)) in rows.into_iter().enumerate() {
        let place = place * 2 + line;
        let mut item = Row::new(title);
        let (color, on) = ui.scheme.accent(4 + line);
        item.icon = Some((icon, color, on));
        item.subtitle = &subtitle;
        item.end = value_width(&value);
        let corners = group_corners(place, count * 2);
        let end = item.draw(canvas, ui, row(group, place), corners);
        ui.value_pill(canvas, end, &value);
    }
}

fn draw_eaters(canvas: &mut Canvas, ui: &Ui, eaters: &[Eater], group: Area) {
    let scheme = &ui.scheme;
    for (place, eater) in eaters.iter().enumerate() {
        let mut item = Row::new(&eater.name);
        let (color, on) = scheme.accent(place);
        item.icon = Some((Icon::APPS, color, on));
        let time = match eater.seconds {
            0..60 => format!("{} s of work", eater.seconds),
            seconds => format!("{} of work", duration(seconds / 60)),
        };
        item.subtitle = &time;
        item.end = (group.width / 3).min(180) + 60;
        let corners = group_corners(place, eaters.len());
        let end = item.draw(canvas, ui, row(group, place), corners);
        let track = Area::new(end.x, end.y + (end.height - 8) / 2, end.width - 60, 8);
        canvas.round(track, 4, scheme.secondary_container, 256);
        let part = track.width * i32::from(eater.percent.min(100)) / 100;
        let part = Area::new(track.x, track.y, part.max(8), 8);
        canvas.round(part, 4, scheme.primary, 256);
        let text = format!("{} %", eater.percent);
        ui.value_pill(canvas, end, &text);
    }
}

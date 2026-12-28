//! The pages about the device and about what is running.

use super::pages::{TASK_ROW, card, section};
use super::view::{Model, Target, View};
use alloc::format;
use alloc::string::String;
use uno::abi::PowerInfo;
use uno::calendar::Date;
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::shapes::Shape;
use uno::status_icons::BatteryPill;
use uno::text::{self, Style};
use uno::widgets::{Button, GROUP_GAP, Kind, Row, Ui, group_corners, value_width};

const SECTION: i32 = super::pages::SECTION;

pub fn duration(minutes: u64) -> String {
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {} min", minutes / 60, minutes % 60)
    }
}

/// Bytes as a number with a unit that fits.
fn size(bytes: u64) -> String {
    let mebibytes = bytes >> 20;
    if mebibytes < 4096 {
        format!("{mebibytes} MiB")
    } else {
        format!("{}.{} GiB", mebibytes >> 10, (mebibytes % 1024) * 10 / 1024)
    }
}

fn bar(canvas: &mut Canvas, ui: &Ui, area: Area, used: u64, total: u64) {
    let track = Area::new(area.x, area.y + (area.height - 8) / 2, area.width, 8);
    canvas.round(track, 4, ui.scheme.secondary_container, 256);
    let part = u128::from(used.min(total)) * track.width.max(0) as u128 / u128::from(total.max(1));
    if part > 0 {
        let full = Area::new(track.x, track.y, (part as i32).max(8), 8);
        canvas.round(full, 4, ui.scheme.primary, 256);
    }
}

fn hero_area(body: Area) -> Area {
    let height = if body.height < 420 { 88 } else { 128 };
    Area::new(body.x, body.y, body.width, height)
}

fn rename_button() -> Button<'static> {
    Button::new("Rename", Kind::Tonal)
}

pub fn rename_area(window: Area) -> Area {
    let hero = hero_area(View::body(window));
    let width = rename_button().width();
    let y = hero.y + (hero.height - 36) / 2;
    Area::new(hero.right() - 24 - width, y, width, 36)
}

pub fn device(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let scheme = &ui.scheme;
    let model: &Model = &view.model;
    let window = canvas.area();
    let body = View::body(window);
    let hero = hero_area(body);
    let (width, height) = model.screen;
    let running = format!("Running for {}", duration(model.running));
    let title = (model.device_name.as_str(), Style::TITLE_LARGE);
    let rename = rename_area(window);
    let shape = Shape::Cookie(10);
    card(
        canvas,
        ui,
        hero,
        shape,
        (Icon::AUTO_AWESOME, None),
        title,
        ["miloOS on unoKernel", &running],
        rename.width + 16,
    );
    let mut button = rename_button();
    button.touch = view.hover.touch(Target::DeviceName);
    button.draw(canvas, ui, rename);

    let (total, free) = model.memory;
    let used = total.saturating_sub(free);
    let memory = format!("{} used of {}", size(used), size(total));
    let (files, file_part) = match &model.files {
        Some(Ok((total, free))) => (
            format!("{} free of {}", size(*free), size(*total)),
            Some((total.saturating_sub(*free), *total)),
        ),
        Some(Err(error)) => (error.clone(), None),
        None => (String::new(), None),
    };
    let screen = format!("{width} × {height} pixels");
    let clock = match &model.clock {
        Some(Ok(time)) => {
            let date = Date::from_seconds(*time);
            format!(
                "{}, {}-{:02}-{:02}  {:02}:{:02}",
                date.weekday_name(),
                date.year,
                date.month,
                date.day,
                date.hour,
                date.minute
            )
        }
        Some(Err(error)) => error.clone(),
        None => String::new(),
    };
    let (state, percent, minutes) = model.power;
    let battery = model.has_battery().then(|| {
        let charging = state & PowerInfo::CHARGING != 0;
        let mut text = format!("{percent} %");
        if charging {
            text.push_str(", charging");
        }
        if minutes > 0 {
            let what = if charging { "until full" } else { "left" };
            text.push_str(&format!(", {} {what}", duration(minutes.into())));
        }
        text
    });
    let icon = if state & PowerInfo::CHARGING != 0 {
        Icon::BATTERY_CHARGING
    } else {
        Icon::BATTERY
    };
    let pill = BatteryPill {
        percent: percent.min(100) as u8,
        is_charging: state & PowerInfo::CHARGING != 0,
        shows_number: true,
    };
    // An icon, a title, a quiet line, a value for a pill, and how full it is.
    type Line<'a> = (Icon, &'a str, &'a str, &'a str, Option<(u64, u64)>);
    let rows: [Option<Line>; 5] = [
        Some((Icon::MEMORY, "Memory", &memory, "", Some((used, total)))),
        Some((Icon::FOLDER, "Files", &files, "", file_part)),
        Some((Icon::IMAGE, "Screen", "", &screen, None)),
        Some((Icon::SCHEDULE, "Clock", "", &clock, None)),
        battery
            .as_deref()
            .map(|text| (icon, "Battery", text, "", None)),
    ];
    let count = rows.iter().flatten().count();
    let battery = pill.size(22);
    let top = hero.bottom() + 12;
    section(canvas, ui, body.x, top, "This device");
    let top = top + SECTION;
    // They get lower in a window that does not have room for them.
    let room = body.bottom() - top;
    let step = (room / count.max(1) as i32).clamp(44, 58);
    for (place, (icon, title, subtitle, value, part)) in rows.into_iter().flatten().enumerate() {
        let y = top + place as i32 * step;
        let area = Area::new(body.x, y, body.width, step - GROUP_GAP);
        let mut row = Row::new(title);
        let (color, on) = scheme.accent(place);
        row.icon = Some((icon, color, on));
        row.subtitle = subtitle;
        let pill_width = if value.is_empty() {
            0
        } else {
            value_width(value)
        };
        let bar_width = if part.is_some() {
            (body.width / 3).min(180)
        } else {
            0
        };
        let between = if pill_width > 0 && bar_width > 0 {
            16
        } else {
            0
        };
        let is_battery = title == "Battery";
        row.end = if is_battery {
            battery.0
        } else {
            bar_width + between + pill_width
        };
        let end = row.draw(canvas, ui, area, group_corners(place, count));
        if pill_width > 0 {
            ui.value_pill(canvas, end, value);
        }
        if is_battery {
            let y = end.y + (end.height - battery.1) / 2;
            canvas.battery_pill(end.x, y, battery.1, &pill, scheme.on_surface, 256);
        }
        if let Some((used, total)) = part {
            let place = Area::new(end.x, end.y, bar_width, end.height);
            bar(canvas, ui, place, used, total);
        }
    }
}

pub fn tasks(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let scheme = &ui.scheme;
    let window = canvas.area();
    let body = View::body(window);
    let (list, scroll) = view.list(window);
    let tasks = &view.model.tasks;
    // Where the columns start, from the right edge.
    let kind = body.right() - 230;
    let number = body.right() - 124;
    let threads = body.right() - 24;
    let small = Style::SMALL;
    let quiet = scheme.on_surface_quiet;
    let y = body.y + 6;
    canvas.write(body.x + 44, y, small, "Name", quiet);
    canvas.write(kind, y, small, "Kind", quiet);
    let right = |canvas: &mut Canvas, x: i32, y, style: Style, text: &str, color| {
        canvas.write(x - text::width(style, text), y, style, text, color);
    };
    right(canvas, number, y, small, "Number", quiet);
    right(canvas, threads, y, small, "Threads", quiet);
    if tasks.is_empty() {
        ui.empty(
            canvas,
            list,
            Icon::BAR_CHART,
            "No tasks",
            "Nothing is running.",
        );
        return;
    }
    let count = scroll.shown.min(scroll.total - scroll.first);
    let shown = tasks.iter().skip(scroll.first).take(scroll.shown);
    for (row, task) in shown.enumerate() {
        let y = list.y + row as i32 * (TASK_ROW + 2);
        let area = Area::new(list.x, y, list.width, TASK_ROW);
        canvas.round(area, group_corners(row, count), scheme.container, 256);
        let middle = area.y + TASK_ROW / 2;
        let dot = if task.is_running {
            scheme.primary
        } else {
            scheme.outline
        };
        canvas.circle(area.x + 24, middle, 4, dot, 256);
        let place = Area::new(area.x + 44, y, kind - area.x - 56, TASK_ROW);
        canvas.write_left(place, Style::BODY, &task.name, scheme.on_surface);
        let line = y + (TASK_ROW - Style::BODY.line_height()) / 2;
        let what = if task.is_program { "program" } else { "kernel" };
        canvas.write(kind, line, Style::BODY, what, quiet);
        let id = format!("{}", task.id);
        right(canvas, number, line, Style::BODY, &id, quiet);
        let count = format!("{}", task.threads);
        right(canvas, threads, line, Style::BODY, &count, quiet);
    }
}

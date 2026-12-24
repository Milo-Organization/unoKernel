//! The pages for the network and the sound, and what all pages share.

use super::view::{Target, View};
use alloc::format;
use uno::abi::WifiInfo;
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::shapes::Shape;
use uno::status_icons::strength_of;
use uno::text::Style;
use uno::widgets::{
    Button, GROUP_GAP, Kind, Row, SLIDER_HEIGHT, SWITCH_HEIGHT, SWITCH_WIDTH, Ui, group_corners,
};

/// The room of a title above a group.
pub(super) const SECTION: i32 = 26;
const CARD: i32 = 104;
/// Where the list of networks starts, from the top of the page.
pub const NETWORK_LIST: i32 = SECTION + CARD + 12 + SECTION;
pub const NETWORK_ROW: i32 = 56;
pub const TASK_LIST: i32 = 34;
pub const TASK_ROW: i32 = 40;

pub fn network_row(list: Area, row: usize) -> Area {
    let y = list.y + row as i32 * (NETWORK_ROW + 2);
    Area::new(list.x, y, list.width, NETWORK_ROW)
}

pub fn leave_area(window: Area) -> Area {
    let body = View::body(window);
    let width = Button::new("Leave", Kind::Tonal).width();
    Area::new(
        body.right() - 20 - width,
        body.y + SECTION + (CARD - 36) / 2,
        width,
        36,
    )
}

pub fn slider_area(window: Area) -> Area {
    let body = View::body(window);
    let y = body.y + SECTION + 52;
    Area::new(body.x + 20, y, body.width - 40, SLIDER_HEIGHT)
}

/// The row with the switch for no sound at all.
pub fn mute_area(window: Area) -> Area {
    let body = View::body(window);
    let y = body.y + SECTION + 112 + GROUP_GAP;
    Area::new(body.x, y, body.width, 64)
}

/// The title above a group.
pub(super) fn section(canvas: &mut Canvas, ui: &Ui, x: i32, y: i32, title: &str) {
    let place = Area::new(x + 16, y, 400, 20);
    canvas.write_left(place, Style::LABEL, title, ui.scheme.primary);
}

/// A card with a shape and an icon at the left, and two or three lines next to
/// it. With a strength, the icon is the sign of Wi-Fi with so many bars.
#[allow(clippy::too_many_arguments)]
pub(super) fn card(
    canvas: &mut Canvas,
    ui: &Ui,
    area: Area,
    shape: Shape,
    (icon, strength): (Icon, Option<u8>),
    title: (&str, Style),
    lines: [&str; 2],
    end: i32,
) {
    let scheme = &ui.scheme;
    canvas.round(area, 28, scheme.container, 256);
    let radius = (area.height / 2 - 20).min(48);
    let middle = (area.x + 24 + radius, area.y + area.height / 2);
    canvas.shape(middle, radius, shape, 0, scheme.primary_container, 256);
    let square = Area::new(middle.0 - radius, middle.1 - radius, 2 * radius, 2 * radius);
    match strength {
        Some(bars) => {
            canvas.wifi_strength(square, radius, bars, scheme.on_primary_container, 256);
        }
        None => canvas.icon(square, radius, icon, scheme.on_primary_container),
    }
    let x = middle.0 + radius + 20;
    let width = area.right() - 20 - end - x;
    let count = lines.iter().filter(|line| !line.is_empty()).count() as i32;
    let height = title.1.line_height() + count * Style::BODY.line_height() + 4;
    let mut y = area.y + (area.height - height) / 2;
    let place = Area::new(x, y, width, title.1.line_height());
    canvas.write_left(place, title.1, title.0, scheme.on_surface);
    y += title.1.line_height() + 4;
    for line in lines.iter().filter(|line| !line.is_empty()) {
        let place = Area::new(x, y, width, Style::BODY.line_height());
        canvas.write_left(place, Style::BODY, line, scheme.on_surface_quiet);
        y += Style::BODY.line_height();
    }
}

pub fn network(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let scheme = &ui.scheme;
    let window = canvas.area();
    let body = View::body(window);
    let model = &view.model;
    let address = match &model.address {
        Some(Ok([a, b, c, d])) => Some(format!("Address {a}.{b}.{c}.{d}")),
        _ => None,
    };
    let problem = match &model.address {
        Some(Err(error)) => error.as_str(),
        _ => "",
    };
    let (icon, title, state) = match &model.wifi {
        Some((WifiInfo::CONNECTED, name)) => (Icon::WIFI, name.as_str(), "Connected by Wi-Fi"),
        Some((WifiInfo::JOINING, name)) => (Icon::WIFI_1, name.as_str(), "Joining..."),
        // Without Wi-Fi there can still be a cable.
        _ if address.is_some() => (Icon::ETHERNET, "Ethernet", "Connected by cable"),
        Some(_) => (Icon::WIFI_OFF, "Not connected", problem),
        None => (
            Icon::WIFI_OFF,
            "Not connected",
            "There is no Wi-Fi card that works",
        ),
    };
    section(canvas, ui, body.x, body.y, "Connection");
    let area = Area::new(body.x, body.y + SECTION, body.width, CARD);
    let end = if model.can_leave() {
        leave_area(window).width + 12
    } else {
        0
    };
    let second = address.as_deref().unwrap_or("");
    let bars = match &model.wifi {
        Some((WifiInfo::CONNECTED, name)) => model
            .networks
            .iter()
            .find(|network| network.name == *name)
            .map(|network| strength_of(network.signal)),
        _ => None,
    };
    let shape = Shape::Cookie(8);
    card(
        canvas,
        ui,
        area,
        shape,
        (icon, bars),
        (title, Style::TITLE),
        [state, second],
        end,
    );
    if model.can_leave() {
        let mut leave = Button::new("Leave", Kind::Tonal);
        leave.touch = view.hover.touch(Target::Leave);
        leave.draw(canvas, ui, leave_area(window));
    }
    let y = body.y + SECTION + CARD + 12;
    section(canvas, ui, body.x, y, "Networks in reach");

    let (list, scroll) = view.list(window);
    if scroll.total == 0 {
        let (title, text) = if model.wifi.is_some() {
            (
                "No networks",
                "Nothing is in reach. This list fills by itself.",
            )
        } else {
            ("No Wi-Fi", "A cable still works, if there is one.")
        };
        ui.empty(canvas, list, Icon::WIFI_OFF, title, text);
        return;
    }
    let shown = model.networks.iter().skip(scroll.first).take(scroll.shown);
    let count = scroll.shown.min(scroll.total - scroll.first);
    for (row, network) in shown.enumerate() {
        let is_current =
            matches!(&model.wifi, Some((WifiInfo::CONNECTED, name)) if *name == network.name);
        let mut item = Row::new(&network.name);
        item.icon = Some(if is_current {
            (Icon::WIFI, scheme.primary, scheme.on_primary)
        } else {
            (
                Icon::WIFI,
                scheme.secondary_container,
                scheme.on_secondary_container,
            )
        });
        item.strength = Some(strength_of(network.signal));
        item.subtitle = match network.security {
            _ if is_current => "Connected",
            WifiInfo::OPEN => "Open",
            WifiInfo::PASSWORD => "With a password",
            _ => "This kind of security is not supported",
        };
        item.touch = view.hover.touch(Target::Network(scroll.first + row));
        item.end = 24;
        let corners = group_corners(row, count);
        let end = item.draw(canvas, ui, network_row(list, row), corners);
        let mark = if is_current {
            Some(Icon::CHECK)
        } else if network.security == WifiInfo::OPEN {
            None
        } else {
            Some(Icon::LOCK)
        };
        if let Some(mark) = mark {
            canvas.icon(end, 18, mark, scheme.on_surface_quiet);
        }
    }
}

pub fn sound(canvas: &mut Canvas, ui: &Ui, view: &View) {
    let scheme = &ui.scheme;
    let window = canvas.area();
    let body = View::body(window);
    let volume = match &view.model.volume {
        Some(Ok(volume)) => *volume,
        Some(Err(error)) => {
            let area = Area::new(body.x, body.y, body.width, body.height);
            ui.empty(canvas, area, Icon::VOLUME_OFF, "No sound", error);
            return;
        }
        None => return,
    };
    section(canvas, ui, body.x, body.y, "Volume");
    let area = Area::new(body.x, body.y + SECTION, body.width, 112);
    canvas.round(area, group_corners(0, 2), scheme.container, 256);
    let icon = match volume {
        0 => Icon::VOLUME_OFF,
        1..=50 => Icon::VOLUME_DOWN,
        _ => Icon::VOLUME_UP,
    };
    let place = Area::new(area.x + 20, area.y + 14, 24, 28);
    canvas.icon(place, 22, icon, scheme.on_surface);
    let place = Area::new(area.x + 56, area.y + 14, 200, 28);
    canvas.write_left(place, Style::HEADING, "Loudness", scheme.on_surface);
    let place = Area::new(area.x, area.y + 14, area.width - 20, 28);
    ui.value_pill(canvas, place, &format!("{volume} %"));
    let shown = view.slider.value();
    ui.slider(
        canvas,
        slider_area(window),
        shown,
        view.hover.touch(Target::Slider),
    );

    let mut row = Row::new("Mute");
    row.subtitle = "Nothing makes a sound";
    row.touch = view.hover.touch(Target::Mute);
    row.end = SWITCH_WIDTH;
    let end = row.draw(canvas, ui, mute_area(window), group_corners(1, 2));
    let place = Area::new(end.x, end.y + (end.height - SWITCH_HEIGHT) / 2, 0, 0);
    let touch = view.hover.touch(Target::Mute);
    ui.switch(canvas, place, view.mute.value(), touch);

    let y = mute_area(window).bottom() + 12;
    let place = Area::new(body.x + 16, y, body.width - 32, 20);
    let help = "Let go to hear how loud that is. Left and Right change it too.";
    canvas.write_left(place, Style::SMALL, help, scheme.on_surface_quiet);
}

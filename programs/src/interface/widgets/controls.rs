//! Switches, sliders and segments.

use super::{Touch, Ui, clamped};
use crate::graphics::drawing::{Area, Canvas, Corners, mix};
use crate::graphics::icons::Icon;
use crate::graphics::text::{self, Style};

pub const SWITCH_WIDTH: i32 = 52;
pub const SWITCH_HEIGHT: i32 = 30;
pub const SLIDER_HEIGHT: i32 = 44;

const TRACK: i32 = 16;
const HANDLE: i32 = 4;
/// The space between the handle and the two halves of the track.
const SPACE: i32 = 6;

/// How wide the pill of a value is.
pub fn value_width(text: &str) -> i32 {
    text::width(Style::LABEL, text).saturating_add(24).max(40)
}

/// The value of a slider with this area where the pointer is, from 0 to 1000.
pub fn slider_value(area: Area, x: i32) -> i32 {
    let room = area.width.saturating_sub(HANDLE).max(1);
    let along = x.saturating_sub(area.x).saturating_sub(HANDLE / 2);
    (i64::from(along.clamp(0, room)) * 1000 / i64::from(room)) as i32
}

/// Where one of some segments is, which share an area with a gap between them.
pub fn segment_area(area: Area, count: usize, place: usize) -> Area {
    const GAP: i64 = 2;
    let count = count.clamp(1, 64) as i64;
    let place = (place as i64).clamp(0, count - 1);
    let room = i64::from(area.width.max(0)) + GAP;
    let start = |place: i64| room * place / count;
    let x = i64::from(area.x) + start(place);
    let width = (start(place + 1) - start(place) - GAP).max(0);
    Area::new(
        x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        area.y,
        width as i32,
        area.height,
    )
}

impl Ui {
    /// A switch, `SWITCH_WIDTH` by `SWITCH_HEIGHT` from the top left of the
    /// area. `part` says how far on it is, from 0 to 256, so that it can move.
    pub fn switch(&self, canvas: &mut Canvas, area: Area, part: i32, touch: Touch) {
        let scheme = &self.scheme;
        let area = clamped(area);
        let part = part.clamp(0, 256);
        let track = Area::new(area.x, area.y, SWITCH_WIDTH, SWITCH_HEIGHT);
        let color = mix(scheme.container_highest, scheme.primary, part as u32);
        canvas.round(track, SWITCH_HEIGHT / 2, color, 256);
        if part < 128 {
            let alpha = 256 - part as u32 * 2;
            canvas.round_line(track, SWITCH_HEIGHT / 2, 2, scheme.outline, alpha);
        }
        // The knob grows a bit when it is on, and more while it is held.
        let size = if touch == Touch::Pressed {
            26
        } else {
            20 + 4 * part / 256
        };
        let middle = area.x + 15 + (SWITCH_WIDTH - 30) * part / 256;
        let knob = Area::new(
            middle - size / 2,
            area.y + (SWITCH_HEIGHT - size) / 2,
            size,
            size,
        );
        let color = mix(scheme.on_surface_quiet, scheme.on_primary, part as u32);
        if touch != Touch::None {
            let halo = knob.inside(-4);
            canvas.round(halo, i32::MAX / 2, scheme.on_surface, 24);
        }
        canvas.round(knob, i32::MAX / 2, color, 256);
        // A cross or a check says what it is, not only where the knob is.
        if part < 128 {
            let alpha = 256 - part as u32 * 2;
            let color = scheme.container_highest;
            canvas.icon_faded(knob, 14, Icon::CLOSE, color, alpha);
        } else {
            let alpha = (part as u32 - 128) * 2;
            canvas.icon_faded(knob, 16, Icon::CHECK, scheme.primary, alpha);
        }
    }

    /// A value in a small pill at the right end of an area. Returns how wide it
    /// is, which `value_width` also says.
    pub fn value_pill(&self, canvas: &mut Canvas, area: Area, text: &str) -> i32 {
        let area = clamped(area);
        let width = value_width(text).min(area.width);
        let pill = Area::new(
            area.right() - width,
            area.y + (area.height - 28) / 2,
            width,
            28,
        );
        canvas.round(pill, 14, self.scheme.secondary_container, 256);
        let color = self.scheme.on_secondary_container;
        canvas.write_in(pill.inside(4), Style::LABEL, text, color);
        width
    }

    /// A thick track with a thin upright handle. `value` goes from 0 to 1000.
    /// The area is usually `SLIDER_HEIGHT` high.
    pub fn slider(&self, canvas: &mut Canvas, area: Area, value: i32, touch: Touch) {
        let scheme = &self.scheme;
        let area = clamped(area);
        let room = (area.width - HANDLE).max(0);
        let along = (i64::from(room) * i64::from(value.clamp(0, 1000)) / 1000) as i32;
        let x = area.x.saturating_add(along);
        let y = area.y.saturating_add((area.height - TRACK) / 2);
        let outer = TRACK / 2;
        let left = Area::new(area.x, y, along - SPACE, TRACK);
        if !left.is_empty() {
            let corners = Corners {
                top_left: outer,
                top_right: 2,
                bottom_right: 2,
                bottom_left: outer,
            };
            canvas.round(left, corners, scheme.primary, 256);
        }
        let start = x.saturating_add(HANDLE + SPACE);
        let right = Area::new(start, y, area.right().saturating_sub(start), TRACK);
        if !right.is_empty() {
            let corners = Corners {
                top_left: 2,
                top_right: outer,
                bottom_right: outer,
                bottom_left: 2,
            };
            canvas.round(right, corners, scheme.secondary_container, 256);
            // Where it ends, which a small dot shows.
            if right.width > 16 {
                canvas.circle(area.right() - 8, y + TRACK / 2, 2, scheme.primary, 256);
            }
        }
        // The handle gets thinner while it is held.
        let width = if touch == Touch::Pressed { 2 } else { HANDLE };
        let handle = Area::new(
            x.saturating_add((HANDLE - width) / 2),
            area.y,
            width,
            area.height,
        );
        let color = self.touched(scheme.primary, scheme.on_surface, touch);
        canvas.round(handle, i32::MAX / 2, color, 256);
    }

    /// Connected pills to pick one of some things. The chosen one is a whole
    /// pill, and the others only at the outer ends.
    pub fn segments(
        &self,
        canvas: &mut Canvas,
        area: Area,
        texts: &[&str],
        chosen: usize,
        touch: impl Fn(usize) -> Touch,
    ) {
        let area = clamped(area);
        let scheme = &self.scheme;
        for (place, text) in texts.iter().enumerate() {
            let part = segment_area(area, texts.len(), place);
            let pill = area.height / 2;
            let inner = if place == chosen { pill } else { 8 };
            let left = if place == 0 { pill } else { inner };
            let right = if place + 1 == texts.len() {
                pill
            } else {
                inner
            };
            let corners = Corners {
                top_left: left,
                top_right: right,
                bottom_right: right,
                bottom_left: left,
            };
            let (color, on) = if place == chosen {
                (scheme.primary, scheme.on_primary)
            } else {
                (scheme.secondary_container, scheme.on_secondary_container)
            };
            canvas.round(part, corners, self.touched(color, on, touch(place)), 256);
            canvas.write_in(part.inside(4), Style::LABEL, text, on);
        }
    }
}

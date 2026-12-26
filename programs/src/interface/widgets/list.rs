//! Rows that make groups, scroll bars, the navigation at the side, and what is
//! there when a list is empty.

use super::{FAR, Touch, Ui, clamped, wrapped};
use crate::graphics::drawing::{Area, Canvas, Corners};
use crate::graphics::icons::Icon;
use crate::graphics::shapes::Shape;
use crate::graphics::text::Style;

/// The space between the rows of a group.
pub const GROUP_GAP: i32 = 2;

const OUTER: i32 = 24;
const INNER: i32 = 6;
const BADGE: i32 = 36;

/// The corners of a row in a group of some rows: very round at the ends of the
/// group, and only a bit where rows meet.
pub fn group_corners(place: usize, count: usize) -> Corners {
    let top = if place == 0 { OUTER } else { INNER };
    let bottom = if place + 1 >= count { OUTER } else { INNER };
    Corners {
        top_left: top,
        top_right: top,
        bottom_right: bottom,
        bottom_left: bottom,
    }
}

/// One row of a group.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    /// With the colors of the badge that it is in, and of the icon.
    pub icon: Option<(Icon, u32, u32)>,
    pub shape: Shape,
    /// The bars of a Wi-Fi sign in place of the icon, from 0 to 4.
    pub strength: Option<u8>,
    pub title: &'a str,
    /// Small and quiet, below the title. Empty for none.
    pub subtitle: &'a str,
    pub touch: Touch,
    pub is_chosen: bool,
    /// Room that stays free at the right, for what the program puts there.
    pub end: i32,
}

impl<'a> Row<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            icon: None,
            shape: Shape::Circle,
            strength: None,
            title,
            subtitle: "",
            touch: Touch::None,
            is_chosen: false,
            end: 0,
        }
    }

    /// Returns the part at the right that was left free.
    pub fn draw(&self, canvas: &mut Canvas, ui: &Ui, area: Area, corners: Corners) -> Area {
        let scheme = &ui.scheme;
        let (color, on) = if self.is_chosen {
            (scheme.secondary_container, scheme.on_secondary_container)
        } else {
            (scheme.container, scheme.on_surface)
        };
        canvas.round(area, corners, ui.touched(color, on, self.touch), 256);
        // Areas far outside would overflow the sums below.
        let area = clamped(area);
        let mut x = area.x + 16;
        if let Some((icon, badge, on_badge)) = self.icon {
            let middle = (x + BADGE / 2, area.y.saturating_add(area.height / 2));
            // A shape with bumps looks smaller than a circle of the same size.
            let radius = BADGE / 2 + i32::from(self.shape != Shape::Circle);
            canvas.shape(middle, radius, self.shape, 0, badge, 256);
            let place = Area::new(x, area.y, BADGE, area.height);
            match self.strength {
                Some(bars) => canvas.wifi_strength(place, 20, bars, on_badge, 256),
                None => canvas.icon(place, 20, icon, on_badge),
            }
            x += BADGE + 14;
        }
        let end = Area::new(
            area.right() - 16 - self.end.clamp(0, FAR),
            area.y,
            self.end.clamp(0, FAR),
            area.height,
        );
        let width = end.x - 12 - x;
        let title = Style::BODY;
        if self.subtitle.is_empty() {
            let place = Area::new(x, area.y, width, area.height);
            canvas.write_left(place, title, self.title, on);
        } else {
            let small = Style::SMALL;
            let height = title.line_height() + small.line_height();
            let y = area.y.saturating_add((area.height - height) / 2);
            let place = Area::new(x, y, width, title.line_height());
            canvas.write_left(place, title, self.title, on);
            let place = Area::new(x, y + title.line_height(), width, small.line_height());
            let quiet = if self.is_chosen {
                on
            } else {
                scheme.on_surface_quiet
            };
            canvas.write_left(place, small, self.subtitle, quiet);
        }
        end
    }
}

/// How far a list is scrolled. All of the numbers count rows, or lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scroll {
    pub total: usize,
    /// How many fit.
    pub shown: usize,
    pub first: usize,
}

impl Scroll {
    /// The pill that can be dragged, in a track that goes from top to bottom.
    /// Empty if everything fits.
    pub fn thumb(&self, track: Area) -> Area {
        if self.total <= self.shown || track.is_empty() {
            return Area::default();
        }
        let (total, shown) = (self.total as u128, self.shown as u128);
        let height = i64::from(track.height);
        let length = (height as u128 * shown / total) as i64;
        let length = length.clamp(32.min(height), height);
        let last = (self.total - self.shown) as u128;
        let first = (self.first as u128).min(last);
        let y = ((height - length) as u128 * first / last) as i32;
        Area::new(
            track.x,
            track.y.saturating_add(y),
            track.width,
            length as i32,
        )
    }

    /// The first row that puts the top of the thumb at `y`.
    pub fn first_at(&self, track: Area, y: i32) -> usize {
        let last = self.total.saturating_sub(self.shown);
        let thumb = self.thumb(track);
        let room = i64::from(track.height) - i64::from(thumb.height);
        if last == 0 || room <= 0 {
            return 0;
        }
        let along = (i64::from(y) - i64::from(track.y)).clamp(0, room);
        ((along as u128 * last as u128 + room as u128 / 2) / room as u128) as usize
    }

    /// A thin pill that gets thicker under the pointer. The track is usually 12
    /// wide.
    pub fn draw(&self, canvas: &mut Canvas, ui: &Ui, track: Area, touch: Touch) {
        let thumb = self.thumb(track);
        if thumb.is_empty() {
            return;
        }
        let (width, alpha) = match touch {
            Touch::None => (4, 110),
            Touch::Over => (8, 160),
            Touch::Pressed => (8, 220),
        };
        let pill = Area::new(
            thumb.x.saturating_add((thumb.width - width) / 2),
            thumb.y,
            width,
            thumb.height,
        );
        canvas.round(pill, i32::MAX / 2, ui.scheme.on_surface_quiet, alpha);
    }
}

/// One entry of the navigation at the side of a window. The pill behind the
/// chosen one gets drawn on its own, so that it can move.
#[derive(Clone, Copy, Debug)]
pub struct NavItem<'a> {
    pub icon: Icon,
    pub text: &'a str,
    /// The colors of the pill with the icon.
    pub colors: (u32, u32),
    pub touch: Touch,
}

impl NavItem<'_> {
    /// The area is usually 48 high.
    pub fn draw(&self, canvas: &mut Canvas, ui: &Ui, area: Area, is_chosen: bool) {
        let area = clamped(area);
        let scheme = &ui.scheme;
        if !is_chosen && self.touch != Touch::None {
            let strength = if self.touch == Touch::Over { 18 } else { 34 };
            canvas.round(area, i32::MAX / 2, scheme.on_surface, strength);
        }
        let pill = Area::new(area.x + 8, area.y + (area.height - 32) / 2, 44, 32);
        canvas.round(pill, i32::MAX / 2, self.colors.0, 256);
        canvas.icon(pill, 20, self.icon, self.colors.1);
        let x = pill.right() + 12;
        let place = Area::new(x, area.y, area.right() - x - 12, area.height);
        let color = if is_chosen {
            scheme.on_secondary_container
        } else {
            scheme.on_surface
        };
        canvas.write_left(place, Style::HEADING, self.text, color);
    }
}

impl Ui {
    /// What is behind the chosen entry of the navigation.
    pub fn nav_pill(&self, canvas: &mut Canvas, area: Area) {
        canvas.round(area, i32::MAX / 2, self.scheme.secondary_container, 256);
    }

    /// For a list without anything in it: a big scalloped shape with an icon, a
    /// title and a text, in the middle of the area.
    pub fn empty(&self, canvas: &mut Canvas, area: Area, icon: Icon, title: &str, text: &str) {
        const RADIUS: i32 = 56;
        let area = clamped(area);
        let scheme = &self.scheme;
        let width = (area.width - 48).clamp(0, 360);
        let lines = wrapped(Style::BODY, text, width).take(3).count() as i32;
        let height =
            2 * RADIUS + 20 + Style::TITLE.line_height() + 4 + lines * Style::BODY.line_height();
        let mut y = area.y.saturating_add(((area.height - height) / 2).max(0));
        let middle = area.x.saturating_add(area.width / 2);
        let color = scheme.secondary_container;
        canvas.shape(
            (middle, y + RADIUS),
            RADIUS,
            Shape::Cookie(12),
            0,
            color,
            256,
        );
        let square = Area::new(middle - RADIUS, y, 2 * RADIUS, 2 * RADIUS);
        canvas.icon(square, 48, icon, scheme.on_secondary_container);
        y += 2 * RADIUS + 20;
        let place = Area::new(area.x + 16, y, area.width - 32, Style::TITLE.line_height());
        canvas.write_in(place, Style::TITLE, title, scheme.on_surface);
        y += Style::TITLE.line_height() + 4;
        for line in wrapped(Style::BODY, text, width).take(3) {
            let height = Style::BODY.line_height();
            let place = Area::new(area.x + 16, y, area.width - 32, height);
            canvas.write_in(place, Style::BODY, line, scheme.on_surface_quiet);
            y += height;
        }
    }
}

//! The battery and Wi-Fi signs of the status line, bold and solid like on a new
//! Android phone. They show how much there is, which the plain `icons` cannot.
//!
//! All shapes are given in hundredths of the units of the drawings that they
//! follow: the battery is 12 units high, the Wi-Fi sign sits on a grid of 24.

#[path = "status_icons/path.rs"]
mod path;

use super::drawing::{Area, Canvas, Corners, coverage, mix};
use super::text::{self, Font, Style};
use path::Path;

/// Green while charging, and red when there is not much left.
const CHARGING: u32 = 0x1F_C949;
const LOW: u32 = 0xFF_2A14;
/// The text on a battery with a light color.
const DARK: u32 = 0x20_2124;
/// From this many percent down the battery is red.
const LOW_PERCENT: u8 = 20;
const SMALLEST: i32 = 8;
const BIGGEST: i32 = 40;
/// Enough pixels for the biggest battery with its bolt.
const BATTERY_MASK: usize = 96 * 42;
const BIGGEST_WIFI: i32 = 64;
const WIFI_MASK: usize = (BIGGEST_WIFI * BIGGEST_WIFI) as usize;

/// What a lying battery shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BatteryPill {
    pub percent: u8,
    pub is_charging: bool,
    /// Whether the percent are written inside.
    pub shows_number: bool,
}

/// The corners of the bolt, going the same way round as `Path::circle`.
const BOLT: [(i32, i32); 6] = [
    (2380, 520),
    (2660, 520),
    (2180, 1060),
    (2290, 680),
    (2020, 680),
    (2460, 160),
];

impl BatteryPill {
    /// The width and height that the pill takes, with the nib or the bolt.
    pub fn size(&self, height: i32) -> (i32, i32) {
        let height = height.clamp(SMALLEST, BIGGEST);
        let width = if self.is_charging { 2700 } else { 2450 };
        ((width * height + 1199) / 1200, height)
    }
}

/// Whether a color is closer to white than to black.
fn is_light(color: u32) -> bool {
    let [_, red, green, blue] = color.to_be_bytes().map(u32::from);
    red * 2 + green * 7 + blue > 128 * 10
}

/// The bolt, or the bolt made bigger on all sides by one unit.
fn bolt(height: i32, origin: (i32, i32), is_wide: bool) -> Path {
    let mut path = Path::new(height, 1200, origin);
    path.polygon(&BOLT);
    if is_wide {
        for (i, &from) in BOLT.iter().enumerate() {
            path.thick_line(from, BOLT[(i + 1) % BOLT.len()], 100);
            path.circle(from, 100);
        }
    }
    path
}

impl Canvas<'_> {
    /// Draws a lying battery with its top left corner at `x` and `y`.
    /// `BatteryPill::size` says how much room it takes; alpha 0..=256.
    pub fn battery_pill(
        &mut self,
        x: i32,
        y: i32,
        height: i32,
        pill: &BatteryPill,
        color: u32,
        alpha: u32,
    ) {
        let height = height.clamp(SMALLEST, BIGGEST);
        let alpha = alpha.min(256);
        let room = Area::new(x, y, height * 3, height);
        if alpha == 0 || self.visible(&room).is_empty() {
            return;
        }
        // Whole pixels for the sides of the body, so that they are sharp.
        let pixels = |units: i32| (units * height + 600) / 1200;
        let body = Area::new(x, y, pixels(2200), height);
        let corners = Corners::from(pixels(380));
        let percent = pill.percent.min(100);
        let fill_color = if pill.is_charging {
            CHARGING
        } else if percent <= LOW_PERCENT {
            LOW
        } else {
            color
        };
        let track = if is_light(color) { 154 } else { 90 };
        // How far the fill goes, in 1/64 pixels. The nib is its last part.
        let length = if pill.is_charging { 2200 } else { 2340 };
        let filled = i32::from(percent) * length * height / 100 * 64 / 1200;

        let mask_width = pixels(2760) + 2;
        let mask_size = (mask_width * height) as usize;
        let mut mask = [0; BATTERY_MASK];
        let mask = &mut mask[..mask_size.min(BATTERY_MASK)];
        let mask_pixels = |mask: &mut [u32], path: &Path, color: u32| {
            Canvas::new(mask, mask_width as u32, height as u32).paint(path, color, 256);
        };
        if pill.is_charging {
            mask_pixels(mask, &bolt(height, (0, 0), true), 0xFF_FFFF);
        }

        let visible = self.visible(&body);
        for row in visible.y..visible.bottom() {
            let from = (row - y) * mask_width + (visible.x - x);
            for (column, pixel) in (visible.x..).zip(self.row(row, visible.x..visible.right())) {
                let gap = mask[(from + column - visible.x) as usize] & 0xFF;
                let cover = coverage(&body, &corners, column, row) * (255 - gap) / 255;
                // The part of this column that is filled, 0..=256.
                let part = (filled - (column - x) * 64).clamp(0, 64) as u32 * 4;
                let empty = (256 - part) * track / 256;
                let strength = part + empty;
                if strength == 0 {
                    continue;
                }
                let paint = mix(color, fill_color, part * 256 / strength);
                let amount = cover * strength / 256 * alpha / 256;
                *pixel = mix(*pixel, paint, amount);
            }
        }

        if !pill.is_charging {
            self.battery_nib(
                x, y, height, body.width, filled, color, fill_color, track, alpha,
            );
        }

        if pill.shows_number {
            mask.fill(0);
            let mut canvas = Canvas::new(mask, mask_width as u32, height as u32);
            write_percent(&mut canvas, percent, height, body.width, pill.is_charging);
            if pill.is_charging {
                canvas.paint(&bolt(height, (0, 0), true), 0, 256);
            }
            let ink = if is_light(color) { DARK } else { 0xFF_FFFF };
            self.stamp(Area::new(x, y, mask_width, height), mask, ink, alpha);
        }

        if pill.is_charging {
            self.paint(&bolt(height, (x, y), false), color, alpha);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn battery_nib(
        &mut self,
        x: i32,
        y: i32,
        height: i32,
        body: i32,
        filled: i32,
        color: u32,
        fill_color: u32,
        track: u32,
        alpha: u32,
    ) {
        // Always with a gap to the body, also when the units get tiny.
        let start = ((2300 * height + 600) / 1200).max(body + 1);
        let width = (140 * height * 64 / 1200).max(64);
        let mut nib = Path::new(height, 1200, (x.saturating_add(start), y));
        // In units again, from the left side of the nib.
        let right = width * 1200 / (height * 64);
        let radius = right.min(130);
        nib.round_box((0, 330), (right, 870), [0, radius, radius, 0]);
        self.paint(&nib, color, track * alpha / 256);
        // The fill goes on in the nib, where it starts again after the gap.
        let part = filled - 2200 * height * 64 / 1200;
        if part > 0 {
            let clip = self.clip;
            let columns = (part.min(width) + 32) / 64;
            self.clip = clip.overlap(&Area::new(x.saturating_add(start), y, columns, height));
            self.paint(&nib, fill_color, alpha);
            self.clip = clip;
        }
    }

    /// Paints a color where a mask of gray pixels says so.
    fn stamp(&mut self, area: Area, mask: &[u32], color: u32, alpha: u32) {
        let visible = self.visible(&area);
        for y in visible.y..visible.bottom() {
            let from = ((y - area.y) * area.width + (visible.x - area.x)) as usize;
            let row = self.row(y, visible.x..visible.right());
            let Some(mask) = mask.get(from..from + row.len()) else {
                return;
            };
            for (pixel, &gray) in row.iter_mut().zip(mask) {
                let gray = gray & 0xFF;
                if gray != 0 {
                    *pixel = mix(*pixel, color, (gray + (gray >> 7)) * alpha / 256);
                }
            }
        }
    }

    /// The Wi-Fi sign for a strength of 0 to 4: a dot and two thick arcs. What
    /// is missing stays visible, but faint. `size` is the side of its square,
    /// which goes in the middle of the area.
    pub fn wifi_strength(&mut self, area: Area, size: i32, strength: u8, color: u32, alpha: u32) {
        let (x, y, size) = middle(area, size);
        if !self.visible(&Area::new(x, y, size, size)).is_empty() {
            self.wifi_parts((x, y), size, strength, color, alpha.min(256));
        }
    }

    /// Like `wifi_strength`, with an exclamation mark at the lower right: there
    /// is a connection, but something is wrong with it.
    pub fn wifi_problem(&mut self, area: Area, size: i32, strength: u8, color: u32, alpha: u32) {
        let (x, y, size) = middle(area, size);
        if self.visible(&Area::new(x, y, size, size)).is_empty() {
            return;
        }
        let mut mask = [0; WIFI_MASK];
        let mask = &mut mask[..(size * size) as usize];
        let mut canvas = Canvas::new(mask, size as u32, size as u32);
        canvas.wifi_parts((0, 0), size, strength, 0xFF_FFFF, 256);
        // A round hole, and the mark inside of it.
        let mut hole = Path::new(size, 2400, (0, 0));
        hole.circle((2050, 1660), 500);
        canvas.paint(&hole, 0, 256);
        let mut mark = Path::new(size, 2400, (0, 0));
        mark.round_box((1940, 1290), (2160, 1750), [110; 4]);
        mark.circle((2050, 2010), 130);
        canvas.paint(&mark, 0xFF_FFFF, 256);
        self.stamp(Area::new(x, y, size, size), mask, color, alpha.min(256));
    }

    fn wifi_parts(&mut self, origin: (i32, i32), size: i32, strength: u8, color: u32, alpha: u32) {
        let shade = |is_on: bool| if is_on { alpha } else { alpha * 3 / 10 };
        let mut dot = Path::new(size, 2400, origin);
        dot.circle((1200, 1770), 230);
        self.paint(&dot, color, shade(strength >= 1));
        for (radius, needed) in [(690, 2), (1260, 4)] {
            let mut arc = Path::new(size, 2400, origin);
            arc.thick_arc((1200, 1810), radius, 290, 2240, 920);
            self.paint(&arc, color, shade(strength >= needed));
        }
    }
}

/// Where the square of a sign goes, and how big it is.
fn middle(area: Area, size: i32) -> (i32, i32, i32) {
    let size = size.clamp(4, BIGGEST_WIFI);
    let place = |from: i32, length: i32| from.saturating_add(length.saturating_sub(size) / 2);
    (place(area.x, area.width), place(area.y, area.height), size)
}

/// Writes the number of percent in the middle of the body, with digits that all
/// get the same room.
fn write_percent(canvas: &mut Canvas, percent: u8, height: i32, body: i32, is_charging: bool) {
    let mut digits = [0; 3];
    let mut count = 0;
    let mut rest = percent;
    loop {
        digits[count] = b'0' + rest % 10;
        count += 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    let mut size = (height * 7 + 4) / 8;
    let mut style = Style::new(Font::Bold, size);
    let mut cell = text::width(style, "0");
    // While charging, the gap around the bolt takes a bit of the body.
    let room = if is_charging {
        body * 41 / 44
    } else {
        body - 1
    };
    while cell * count as i32 > room && size > 6 {
        size -= 1;
        style.size = size;
        cell = text::width(style, "0");
    }
    let total = cell * count as i32;
    let mut x = (body - total + 1) / 2;
    if is_charging {
        // Stay left of that gap.
        x = x.min((room - total).max(0));
    }
    // Capital letters and digits are 716 thousandths of the size high.
    let baseline = (height * 1000 + 716 * size + 1000) / 2000;
    for &digit in digits[..count].iter().rev() {
        let digit = [digit];
        let digit = core::str::from_utf8(&digit).unwrap_or("0");
        let space = (cell - text::width(style, digit)) / 2;
        canvas.write(
            x + space,
            baseline - style.ascent(),
            style,
            digit,
            0xFF_FFFF,
        );
        x += cell;
    }
}

/// How many bars a Wi-Fi signal is worth, 0..=4.
pub fn strength_of(signal_dbm: i32) -> u8 {
    match signal_dbm {
        -55.. => 4,
        -66.. => 3,
        -77.. => 2,
        -88.. => 1,
        _ => 0,
    }
}

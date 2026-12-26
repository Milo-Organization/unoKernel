//! Rounded icons, which get drawn smoothly at any size.
//!
//! Most come from Material Symbols by Google, and the rest are drawn to match
//! them. `tools/make-fonts.py` puts all of them into one file, on a grid of 960.
//! `assets/icons/README.md` says where they come from.

use super::drawing::{Area, Canvas};
use super::outline::{self, Packed};

/// One of the icons. `_FILL` marks the filled ones, for what is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Icon(u16);

// The names: `impl Icon { pub const SEARCH: Icon = Icon(0); ... }`
include!("../../../assets/icons/icons.rs");

const DATA: &[u8] = include_bytes!("../../../assets/icons/icons.bin");
/// The width and height of the grid that the icons are drawn on.
const GRID: i32 = 960;
const BIGGEST: i32 = 4096;

fn number(at: usize) -> usize {
    match DATA.get(at..at + 2) {
        Some(&[low, high]) => usize::from(u16::from_le_bytes([low, high])),
        _ => 0,
    }
}

impl Icon {
    fn outline(self) -> &'static [u8] {
        // After the mark and the count come the offsets, one more than icons.
        let count = number(4);
        let at = 6 + 2 * usize::from(self.0);
        let outlines = 6 + 2 * (count + 1);
        DATA.get(outlines + number(at)..outlines + number(at + 2))
            .unwrap_or(&[])
    }
}

/// Where the square of an icon goes: in the middle of an area.
fn square(area: Area, size: i32) -> Area {
    let size = size.clamp(0, BIGGEST);
    let middle = |from: i32, length: i32| from.saturating_add(length.saturating_sub(size) / 2);
    Area::new(
        middle(area.x, area.width),
        middle(area.y, area.height),
        size,
        size,
    )
}

/// The room inside of the `BATTERY` icon at a place, for drawing how full it
/// is. The battery lies on its side, so the level fills this from the left.
/// `status_icons` has a bigger battery with the number in it.
pub fn battery_inside(area: Area, size: i32) -> Area {
    let square = square(area, size);
    let size = square.width;
    let low = |units: i32| (units * size + GRID - 1) / GRID;
    let high = |units: i32| units * size / GRID;
    Area::new(
        square.x.saturating_add(low(170)),
        square.y.saturating_add(low(390)),
        (high(700) - low(170)).max(0),
        (high(570) - low(390)).max(0),
    )
}

impl Canvas<'_> {
    /// Draws an icon of a size in the middle of an area.
    pub fn icon(&mut self, area: Area, size: i32, icon: Icon, color: u32) {
        self.icon_faded(area, size, icon, color, 256);
    }

    /// Like `icon`, but what is there shines through; alpha 0..=256.
    pub fn icon_faded(&mut self, area: Area, size: i32, icon: Icon, color: u32, alpha: u32) {
        let square = square(area, size);
        if square.is_empty() {
            return;
        }
        // Curves can reach a tiny bit over the edge of the grid.
        let bounds = Area::new(
            square.x.saturating_sub(1),
            square.y.saturating_sub(1),
            square.width + 2,
            square.height + 2,
        );
        if self.visible(&bounds).is_empty() {
            return;
        }
        let origin = (square.x.saturating_mul(64), square.y.saturating_mul(64));
        let steps = Packed::new(icon.outline(), square.width, GRID, origin, false);
        outline::fill_within(self, bounds, steps, color, alpha, None);
    }
}

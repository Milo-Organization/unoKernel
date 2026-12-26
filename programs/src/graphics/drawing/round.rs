//! Round corners with smooth edges.
//!
//! Only the pixels that the arc goes through have to be mixed. Everything else
//! gets filled in whole rows, so a round area costs hardly more than a sharp one.
//!
//! All lengths in here are in 1/256 of a pixel, so that a pill with an odd
//! height still ends in half circles.

use super::{Area, Canvas};

/// How round each corner of an area is, as a radius in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Corners {
    pub top_left: i32,
    pub top_right: i32,
    pub bottom_right: i32,
    pub bottom_left: i32,
}

impl From<i32> for Corners {
    fn from(radius: i32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }
}

/// One full pixel.
const ONE: i64 = 256;
const HALF: i64 = 128;
/// Longer sides than this are not worked with, so that squares fit in numbers.
const MOST: i64 = 1 << 20;

/// What one corner does to one row, counted from the side that it is at.
#[derive(Clone, Copy, Default)]
pub(super) struct Edge {
    /// The first pixel that has something of the color.
    pub first: i64,
    /// The first pixel that is all inside.
    pub full: i64,
    radius: i64,
    /// How far up or down the row is from the middle of the arc.
    across: i64,
}

impl Edge {
    fn new(radius: i64, from_edge: i64) -> Self {
        let across = radius - from_edge * ONE - HALF;
        if across <= 0 {
            return Self::default();
        }
        // Pixels whose middle is this close to the middle of the arc have
        // something of it, or all of it.
        let outer = (radius + HALF) * (radius + HALF) - across * across;
        let inner = ((radius - HALF) * (radius - HALF) - across * across).max(0);
        let start = radius - HALF;
        Self {
            first: ((start - outer.max(0).isqrt()).div_euclid(ONE) + 1).max(0),
            full: (start - inner.isqrt() + ONE - 1).div_euclid(ONE).max(0),
            radius,
            across,
        }
    }

    /// How much of the pixel is inside, 0..=256.
    fn coverage(&self, column: i64) -> u32 {
        if column >= self.full {
            return 256;
        }
        let along = self.radius - column * ONE - HALF;
        if along <= 0 {
            return 256;
        }
        let distance = (along * along + self.across * self.across).isqrt();
        (self.radius + HALF - distance).clamp(0, ONE) as u32
    }
}

/// An area with its corners, ready to be asked about its rows.
#[derive(Clone, Copy)]
pub(super) struct Rounded {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    /// Top left, top right, bottom right, bottom left.
    radii: [i64; 4],
}

impl Rounded {
    pub fn new(area: &Area, corners: Corners) -> Self {
        let width = i64::from(area.width).clamp(0, MOST * 4);
        let height = i64::from(area.height).clamp(0, MOST * 4);
        let most = (width.min(height) * HALF).min(MOST * ONE);
        let limit = |radius: i32| (i64::from(radius).max(0) * ONE).min(most);
        Self {
            x: area.x.into(),
            y: area.y.into(),
            width,
            height,
            radii: [
                limit(corners.top_left),
                limit(corners.top_right),
                limit(corners.bottom_right),
                limit(corners.bottom_left),
            ],
        }
    }

    /// The left and the right corner of a row, which is counted from the top.
    pub fn row(&self, row: i64) -> (Edge, Edge) {
        let from_bottom = self.height - 1 - row;
        let side = |top: i64, bottom: i64| {
            // The number of rows that a corner reaches over.
            let rows = |radius: i64| (radius + ONE - 1) / ONE;
            if row < rows(top) {
                Edge::new(top, row)
            } else if from_bottom < rows(bottom) {
                Edge::new(bottom, from_bottom)
            } else {
                Edge::default()
            }
        };
        let [top_left, top_right, bottom_right, bottom_left] = self.radii;
        (side(top_left, bottom_left), side(top_right, bottom_right))
    }

    /// How much of the pixel in this column is inside, in a row from `row`.
    pub fn coverage_in(&self, row: &(Edge, Edge), column: i64) -> u32 {
        if column < 0 || column >= self.width {
            return 0;
        }
        row.0
            .coverage(column)
            .min(row.1.coverage(self.width - 1 - column))
    }
}

/// How much of a pixel is inside of a rounded area, 0..=256. For others that
/// work with single pixels.
pub fn coverage(area: &Area, corners: &Corners, x: i32, y: i32) -> u32 {
    let shape = Rounded::new(area, *corners);
    let row = i64::from(y) - shape.y;
    if row < 0 || row >= shape.height {
        return 0;
    }
    shape.coverage_in(&shape.row(row), i64::from(x) - shape.x)
}

/// Mixes a color into one pixel. Exact with 0 and 256.
#[inline]
fn blend(pixel: u32, color: u32, alpha: u32) -> u32 {
    let rest = 256 - alpha;
    let red_blue = (pixel & 0x00FF_00FF) * rest + (color & 0x00FF_00FF) * alpha + 0x0080_0080;
    let green = (pixel & 0x0000_FF00) * rest + (color & 0x0000_FF00) * alpha + 0x0000_8000;
    (red_blue >> 8 & 0x00FF_00FF) | (green >> 8 & 0x0000_FF00)
}

/// Mixes a color into a whole row, two pixels at a time.
fn blend_row(row: &mut [u32], color: u32, alpha: u32) {
    if alpha >= 256 {
        row.fill(color);
        return;
    }
    const PAIR: u64 = 0x00FF_00FF_00FF_00FF;
    let both = u64::from(color) | u64::from(color) << 32;
    let alpha_wide = u64::from(alpha);
    let rest = 256 - alpha_wide;
    let added_red_blue = (both & PAIR) * alpha_wide + 0x0080_0080_0080_0080;
    let added_green = (both >> 8 & PAIR) * alpha_wide + 0x0080_0080_0080_0080;
    let (pairs, last) = row.as_chunks_mut::<2>();
    for pair in pairs {
        let pixels = u64::from(pair[0]) | u64::from(pair[1]) << 32;
        let red_blue = (pixels & PAIR) * rest + added_red_blue;
        let green = (pixels >> 8 & PAIR) * rest + added_green;
        let mixed = (red_blue >> 8 & PAIR) | (green & !PAIR);
        let mixed = mixed & 0x00FF_FFFF_00FF_FFFF;
        *pair = [mixed as u32, (mixed >> 32) as u32];
    }
    for pixel in last {
        *pixel = blend(*pixel, color, alpha);
    }
}

/// The part of `from..to` that is also in `visible`, as columns of a row slice.
fn part(visible: (i64, i64), from: i64, to: i64) -> core::ops::Range<usize> {
    let start = from.clamp(visible.0, visible.1);
    let end = to.clamp(start, visible.1);
    (start - visible.0) as usize..(end - visible.0) as usize
}

impl Canvas<'_> {
    /// Fills an area with smooth round corners. `alpha` is 0..=256. A radius
    /// gets limited to half the size, so a very large one makes a pill.
    pub fn round(&mut self, area: Area, corners: impl Into<Corners>, color: u32, alpha: u32) {
        let visible = self.visible(&area);
        let alpha = alpha.min(256);
        if alpha == 0 || visible.is_empty() {
            return;
        }
        let shape = Rounded::new(&area, corners.into());
        let left = i64::from(visible.x) - shape.x;
        let shown = (left, left + i64::from(visible.width));
        for y in visible.y..visible.bottom() {
            let edges = shape.row(i64::from(y) - shape.y);
            let row = self.row(y, visible.x..visible.right());
            let (start, end) = (edges.0.full, shape.width - edges.1.full);
            blend_row(&mut row[part(shown, start, end)], color, alpha);
            for columns in [
                part(shown, edges.0.first, start),
                part(shown, end.max(start), shape.width - edges.1.first),
            ] {
                for i in columns {
                    let covered = shape.coverage_in(&edges, shown.0 + i as i64);
                    row[i] = blend(row[i], color, (covered * alpha) >> 8);
                }
            }
        }
    }

    /// Only a ring along the edge, inside of the area.
    pub fn round_line(
        &mut self,
        area: Area,
        corners: impl Into<Corners>,
        width: i32,
        color: u32,
        alpha: u32,
    ) {
        let corners = corners.into();
        let visible = self.visible(&area);
        let alpha = alpha.min(256);
        if alpha == 0 || width <= 0 || visible.is_empty() {
            return;
        }
        // From half the size on, nothing is left in the middle.
        if width >= area.width.min(area.height).saturating_add(1) / 2 {
            self.round(area, corners, color, alpha);
            return;
        }
        let smaller = |radius: i32| radius.saturating_sub(width).max(0);
        // The radius of the hole follows the one that the outside really has.
        let most = area.width.min(area.height) / 2;
        let inner = Corners {
            top_left: smaller(corners.top_left.min(most)),
            top_right: smaller(corners.top_right.min(most)),
            bottom_right: smaller(corners.bottom_right.min(most)),
            bottom_left: smaller(corners.bottom_left.min(most)),
        };
        let shape = Rounded::new(&area, corners);
        let hole = Rounded::new(&area.inside(width), inner);
        let border = i64::from(width);
        let left = i64::from(visible.x) - shape.x;
        let shown = (left, left + i64::from(visible.width));
        for y in visible.y..visible.bottom() {
            let number = i64::from(y) - shape.y;
            let edges = shape.row(number);
            let inside = (number >= border && number < border + hole.height)
                .then(|| hole.row(number - border));
            // What is all inside of the hole does not have to be looked at.
            let (skip_from, skip_to) = match &inside {
                Some(inside) => (border + inside.0.full, border + hole.width - inside.1.full),
                None => (shown.1, shown.1),
            };
            let row = self.row(y, visible.x..visible.right());
            let skip_to = skip_to.max(skip_from);
            for columns in [
                part(
                    shown,
                    edges.0.first,
                    skip_from.min(shape.width - edges.1.first),
                ),
                part(
                    shown,
                    skip_to.max(edges.0.first),
                    shape.width - edges.1.first,
                ),
            ] {
                for i in columns {
                    let column = shown.0 + i as i64;
                    let outside = shape.coverage_in(&edges, column);
                    let missing = inside
                        .as_ref()
                        .map_or(0, |inside| hole.coverage_in(inside, column - border));
                    let covered = outside.saturating_sub(missing);
                    row[i] = blend(row[i], color, (covered * alpha) >> 8);
                }
            }
        }
    }

    /// A round dot. It is twice the radius wide, around the point between the
    /// pixels at `center_x` and the one before.
    pub fn circle(&mut self, center_x: i32, center_y: i32, radius: i32, color: u32, alpha: u32) {
        let radius = radius.clamp(0, 1 << 20);
        let area = Area::new(
            center_x.saturating_sub(radius),
            center_y.saturating_sub(radius),
            2 * radius,
            2 * radius,
        );
        self.round(area, radius, color, alpha);
    }

    /// Like `copy`, with smooth round corners. `alpha` is 0..=256.
    pub fn copy_round(
        &mut self,
        area: Area,
        corners: impl Into<Corners>,
        from: &[u32],
        stride: usize,
        alpha: u32,
    ) {
        let visible = self.visible(&area);
        let alpha = alpha.min(256);
        if alpha == 0 || visible.is_empty() {
            return;
        }
        let shape = Rounded::new(&area, corners.into());
        let left = i64::from(visible.x) - shape.x;
        let width = visible.width as usize;
        let shown = (left, left + width as i64);
        for y in visible.y..visible.bottom() {
            let number = i64::from(y) - shape.y;
            let Some(source) = (number as usize)
                .checked_mul(stride)
                .and_then(|start| start.checked_add(left as usize))
                .and_then(|start| from.get(start..start.checked_add(width)?))
            else {
                continue;
            };
            let edges = shape.row(number);
            let row = self.row(y, visible.x..visible.right());
            let (start, end) = (edges.0.full, shape.width - edges.1.full);
            let solid = part(shown, start, end);
            if alpha == 256 {
                row[solid.clone()].copy_from_slice(&source[solid]);
            } else {
                for i in solid {
                    row[i] = blend(row[i], source[i], alpha);
                }
            }
            for columns in [
                part(shown, edges.0.first, start),
                part(shown, end.max(start), shape.width - edges.1.first),
            ] {
                for i in columns {
                    let covered = shape.coverage_in(&edges, shown.0 + i as i64);
                    row[i] = blend(row[i], source[i], (covered * alpha) >> 8);
                }
            }
        }
    }

    /// Lays a see-through color over an area. `alpha` is 0..=256.
    pub fn dim(&mut self, area: Area, color: u32, alpha: u32) {
        let area = self.visible(&area);
        let alpha = alpha.min(256);
        if alpha == 0 {
            return;
        }
        for y in area.y..area.bottom() {
            blend_row(self.row(y, area.x..area.right()), color, alpha);
        }
    }
}

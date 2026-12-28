//! Fills outlines with smooth edges. Every pixel gets exactly the share of its
//! square that is inside, which is worked out with whole numbers only.
//!
//! Each edge leaves behind how much it changes the coverage from one pixel to
//! the next. Adding those up along a row gives the coverage. That happens in
//! bands of a fixed size, so no memory has to be set aside for it.

mod packed;

use super::drawing::{Area, Canvas};
pub(crate) use packed::Packed;

/// One step of an outline, in 1/64 pixels. Curves are quadratic.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// Starts a new ring. The one before gets closed.
    Move(i32, i32),
    Line(i32, i32),
    /// The control point, then the end.
    Curve(i32, i32, i32, i32),
}

impl Step {
    /// Moves everything above `bottom` to the right, by `lean` / 64 of how far
    /// above it is.
    pub(crate) fn leaned(self, bottom: i32, lean: i32) -> Self {
        if lean == 0 {
            return self;
        }
        let at = |x: i32, y: i32| x.saturating_add((bottom.saturating_sub(y) >> 3) * lean / 8);
        match self {
            Self::Move(x, y) => Self::Move(at(x, y), y),
            Self::Line(x, y) => Self::Line(at(x, y), y),
            Self::Curve(a, b, x, y) => Self::Curve(at(a, b), b, at(x, y), y),
        }
    }
}

/// Coordinates further away than this get pulled in, so that sums and products
/// of them always fit. It is more than four million pixels.
const FAR: i32 = 1 << 28;
/// The value of a pixel that is all inside: 64 for its height, times 128 for
/// twice its width.
const FULL: i32 = 64 * 128;
/// The cells of a band, 16 KiB of them.
const BIG: usize = 4096;
/// Enough for a letter of normal text. Clearing this takes a lot less time.
const SMALL: usize = 640;
/// How far a straight piece may be from the curve that it stands for.
const TOLERANCE: i64 = 6;
/// The most pieces of one curve.
const PIECES: i64 = 128;

/// Changes the coverage before it gets used, which text does for contrast.
/// The index is the coverage, 0..=256.
pub(crate) type Contrast = [u16; 257];

/// Fills outlines (nonzero winding) with a color; alpha 0..=256. Any size, also
/// partly off screen.
pub fn fill(
    canvas: &mut Canvas,
    steps: impl Iterator<Item = Step> + Clone,
    color: u32,
    alpha: u32,
) {
    let paint = Paint::new(color, alpha, None);
    fill_with(canvas, bounds_of(steps.clone()), steps, &paint);
}

/// Like `fill`, but what is inside of two rings is a hole (even-odd), no matter
/// which way they go around.
pub fn fill_with_holes(
    canvas: &mut Canvas,
    steps: impl Iterator<Item = Step> + Clone,
    color: u32,
    alpha: u32,
) {
    let mut paint = Paint::new(color, alpha, None);
    paint.has_holes = true;
    fill_with(canvas, bounds_of(steps.clone()), steps, &paint);
}

/// The pixels that an outline is in.
fn bounds_of(steps: impl Iterator<Item = Step>) -> Area {
    let mut low = (FAR, FAR);
    let mut high = (-FAR, -FAR);
    let mut add = |x: i32, y: i32| {
        low = (low.0.min(x), low.1.min(y));
        high = (high.0.max(x), high.1.max(y));
    };
    for step in steps {
        match step {
            Step::Move(x, y) | Step::Line(x, y) => add(x, y),
            Step::Curve(a, b, x, y) => {
                add(a, b);
                add(x, y);
            }
        }
    }
    let (left, top) = (low.0.max(-FAR) >> 6, low.1.max(-FAR) >> 6);
    let (right, bottom) = ((high.0.min(FAR) + 63) >> 6, (high.1.min(FAR) + 63) >> 6);
    Area::new(left, top, (right - left).max(0), (bottom - top).max(0))
}

/// Like `fill`, for someone who already knows which pixels the outline is in.
pub(crate) fn fill_within(
    canvas: &mut Canvas,
    bounds: Area,
    steps: impl Iterator<Item = Step> + Clone,
    color: u32,
    alpha: u32,
    contrast: Option<&Contrast>,
) {
    fill_with(canvas, bounds, steps, &Paint::new(color, alpha, contrast));
}

fn fill_with(
    canvas: &mut Canvas,
    bounds: Area,
    steps: impl Iterator<Item = Step> + Clone,
    paint: &Paint,
) {
    let region = canvas.visible(&bounds);
    if region.is_empty() || paint.alpha == 0 {
        return;
    }
    let cells = (region.width as usize + 2).saturating_mul(region.height as usize);
    if cells <= SMALL {
        let mut cells = [0; SMALL];
        band(canvas, region, &mut cells, steps, paint);
    } else {
        fill_big(canvas, region, steps, paint);
    }
}

/// Cuts a region into tiles that fit into the cells.
#[inline(never)]
fn fill_big(
    canvas: &mut Canvas,
    region: Area,
    steps: impl Iterator<Item = Step> + Clone,
    paint: &Paint,
) {
    let mut cells = [0; BIG];
    let mut x = region.x;
    while x < region.right() {
        let width = (region.right() - x).min(BIG as i32 / 2);
        let rows = (BIG / (width as usize + 2)) as i32;
        let mut y = region.y;
        while y < region.bottom() {
            let height = rows.min(region.bottom() - y);
            let tile = Area::new(x, y, width, height);
            band(canvas, tile, &mut cells, steps.clone(), paint);
            y += height;
        }
        x += width;
    }
}

struct Paint<'a> {
    color: u32,
    alpha: u32,
    contrast: Option<&'a Contrast>,
    has_holes: bool,
}

impl<'a> Paint<'a> {
    fn new(color: u32, alpha: u32, contrast: Option<&'a Contrast>) -> Self {
        Self {
            color,
            alpha: alpha.min(256),
            contrast,
            has_holes: false,
        }
    }
}

/// Like `fill_within`, but it only finds out how much of each pixel is covered, with
/// 255 for all of it. `mask` needs one byte for every pixel of the bounds, and has to be
/// zero. If they are too large, nothing happens, and this returns `false`.
pub(crate) fn cover(
    mask: &mut [u8],
    bounds: Area,
    steps: impl Iterator<Item = Step>,
    contrast: Option<&Contrast>,
) -> bool {
    let (width, height) = (bounds.width as usize, bounds.height as usize);
    let stride = width + 2;
    if stride * height > BIG || width * height > mask.len() {
        return false;
    }
    let mut cells = [0; BIG];
    trace(&mut cells, bounds, steps);
    let rows = cells.chunks_exact(stride).zip(mask.chunks_exact_mut(width));
    for (cells, mask) in rows.take(height) {
        let mut sum = 0;
        for (share, cell) in mask.iter_mut().zip(cells) {
            sum += *cell;
            let mut cover = (sum.unsigned_abs().min(FULL as u32) + 16) >> 5;
            if let Some(table) = contrast {
                cover = u32::from(table[cover as usize]);
            }
            *share = cover.min(255) as u8;
        }
    }
    true
}

/// Puts the edges of an outline into the cells of a tile, which have to be zero.
fn trace(cells: &mut [i32], tile: Area, steps: impl Iterator<Item = Step>) {
    let stride = tile.width as usize + 2;
    let mut edges = Edges {
        cells,
        stride,
        width: tile.width * 64,
        height: tile.height * 64,
        origin: (tile.x * 64, tile.y * 64),
    };
    let mut start = (0, 0);
    let mut pen = (0, 0);
    for step in steps {
        match step {
            Step::Move(x, y) => {
                edges.line(pen, start);
                start = edges.local(x, y);
                pen = start;
            }
            Step::Line(x, y) => {
                let end = edges.local(x, y);
                edges.line(pen, end);
                pen = end;
            }
            Step::Curve(a, b, x, y) => {
                let control = edges.local(a, b);
                let end = edges.local(x, y);
                edges.curve(pen, control, end);
                pen = end;
            }
        }
    }
    edges.line(pen, start);
}

/// Draws the part of an outline that is in a tile. The cells for it are zero
/// before and after.
fn band(
    canvas: &mut Canvas,
    tile: Area,
    cells: &mut [i32],
    steps: impl Iterator<Item = Step>,
    paint: &Paint,
) {
    let stride = tile.width as usize + 2;
    let used = stride * tile.height as usize;
    trace(&mut cells[..used], tile, steps);
    let red_blue = paint.color & 0x00FF_00FF;
    let green = paint.color & 0x0000_FF00;
    for (row, cells) in cells[..used].chunks_exact_mut(stride).enumerate() {
        let y = tile.y + row as i32;
        let pixels = canvas.row(y, tile.x..tile.right());
        let mut sum = 0;
        for (pixel, cell) in pixels.iter_mut().zip(cells.iter_mut()) {
            sum += *cell;
            *cell = 0;
            let mut inside = sum.unsigned_abs();
            if paint.has_holes {
                // Up to one ring it gets more, and up to the second one less.
                inside %= 2 * FULL as u32;
                inside = inside.min(2 * FULL as u32 - inside);
            }
            let mut cover = (inside.min(FULL as u32) + 16) >> 5;
            if cover == 0 {
                continue;
            }
            if let Some(table) = paint.contrast {
                cover = u32::from(table[cover as usize]);
            }
            let amount = (cover * paint.alpha) >> 8;
            if amount >= 256 {
                *pixel = paint.color;
                continue;
            }
            let rest = 256 - amount;
            let one = ((*pixel & 0x00FF_00FF) * rest + red_blue * amount) >> 8;
            let two = ((*pixel & 0x0000_FF00) * rest + green * amount) >> 8;
            *pixel = one & 0x00FF_00FF | two & 0x0000_FF00;
        }
        // The two cells behind the last pixel.
        cells[stride - 2] = 0;
        cells[stride - 1] = 0;
    }
}

/// Where the edges of one tile go. All points are in 1/64 pixels from its top
/// left corner.
struct Edges<'a> {
    cells: &'a mut [i32],
    stride: usize,
    width: i32,
    height: i32,
    origin: (i32, i32),
}

type Point = (i32, i32);

impl Edges<'_> {
    fn local(&self, x: i32, y: i32) -> Point {
        (
            x.clamp(-FAR, FAR).saturating_sub(self.origin.0),
            y.clamp(-FAR, FAR).saturating_sub(self.origin.1),
        )
    }

    /// Whether nothing of a box can change a pixel of the tile.
    fn misses(&self, left: i32, top: i32, bottom: i32) -> bool {
        bottom <= 0 || top >= self.height || left >= self.width
    }

    fn curve(&mut self, from: Point, control: Point, to: Point) {
        let top = from.1.min(control.1).min(to.1);
        let bottom = from.1.max(control.1).max(to.1);
        let left = from.0.min(control.0).min(to.0);
        if self.misses(left, top, bottom) {
            return;
        }
        // Left of the tile, only how far something goes down counts.
        if from.0.max(control.0).max(to.0) <= 0 {
            self.line(from, to);
            return;
        }
        let bend = |a: i32, b: i32, c: i32| i64::from(a) - 2 * i64::from(b) + i64::from(c);
        let bend_x = bend(from.0, control.0, to.0);
        let bend_y = bend(from.1, control.1, to.1);
        // A curve is at most a quarter of its bend away from the straight line,
        // and n pieces make that n * n times smaller.
        let needed = bend_x.abs().max(bend_y.abs()) / (4 * TOLERANCE);
        let mut pieces = 1;
        while pieces * pieces <= needed && pieces < PIECES {
            pieces += 1;
        }
        if pieces == 1 {
            self.line(from, to);
            return;
        }
        // Forward differences, with 24 more bits.
        let part = (1 << 24) / (pieces * pieces);
        let first = |a: i32, b: i32, bend: i64| (2 * i64::from(b - a) * pieces + bend) * part;
        let mut x = (i64::from(from.0) << 24) + (1 << 23);
        let mut y = (i64::from(from.1) << 24) + (1 << 23);
        let mut step_x = first(from.0, control.0, bend_x);
        let mut step_y = first(from.1, control.1, bend_y);
        let mut pen = from;
        for _ in 1..pieces {
            x += step_x;
            y += step_y;
            step_x += 2 * bend_x * part;
            step_y += 2 * bend_y * part;
            let next = ((x >> 24) as i32, (y >> 24) as i32);
            self.line(pen, next);
            pen = next;
        }
        self.line(pen, to);
    }

    /// Cuts an edge into one part for every row of pixels.
    fn line(&mut self, from: Point, to: Point) {
        if from.1 == to.1 || self.misses(from.0.min(to.0), from.1.min(to.1), from.1.max(to.1)) {
            return;
        }
        // Always go down, and remember whether the edge goes up.
        let (from, to, sign) = if from.1 < to.1 {
            (from, to, 1)
        } else {
            (to, from, -1)
        };
        let top = from.1.max(0);
        let bottom = to.1.min(self.height);
        let across = |y: i32| {
            if y == from.1 {
                from.0
            } else if y == to.1 {
                to.0
            } else {
                between(from.1, from.0, to.1, to.0, y)
            }
        };
        let mut y = top;
        let mut x = across(y);
        while y < bottom {
            let row = y >> 6;
            let next_y = ((row + 1) * 64).min(bottom);
            let next_x = across(next_y);
            self.row(row as usize * self.stride, (x, y), (next_x, next_y), sign);
            (x, y) = (next_x, next_y);
        }
    }

    /// One part of an edge, which is in a single row of pixels.
    fn row(&mut self, start: usize, from: Point, to: Point, sign: i32) {
        // Always go to the right.
        let (mut left, mut right, sign) = if from.0 <= to.0 {
            (from, to, sign)
        } else {
            (to, from, -sign)
        };
        if right.0 <= 0 {
            // All pixels of the row are on the right side of this.
            self.cells[start] += (right.1 - left.1) * sign * 128;
            return;
        }
        if left.0 >= self.width {
            return;
        }
        if left.0 < 0 {
            let y = between(left.0, left.1, right.0, right.1, 0);
            self.cells[start] += (y - left.1) * sign * 128;
            left = (0, y);
        }
        if right.0 > self.width {
            right = (
                self.width,
                between(left.0, left.1, right.0, right.1, self.width),
            );
        }
        let mut column = left.0 >> 6;
        let (mut x, mut y) = left;
        let cells = &mut self.cells[start..start + self.stride];
        let mut add = |column: i32, from_x: i32, to_x: i32, height: i32| {
            let edge = column * 64;
            let rest = (from_x - edge) + (to_x - edge);
            let height = height * sign;
            cells[column as usize] += height * (128 - rest);
            cells[column as usize + 1] += height * rest;
        };
        let (width, height) = (right.0 - left.0, right.1 - left.1);
        while (column + 1) * 64 < right.0 {
            let next_x = (column + 1) * 64;
            // Small enough for 32 bits, as it is inside of one row.
            let next_y = left.1 + (next_x - left.0) * height / width;
            add(column, x, next_x, next_y - y);
            (x, y) = (next_x, next_y);
            column += 1;
        }
        add(column, x, right.0, right.1 - y);
    }
}

/// The value at `at` of the straight line from one point to another.
fn between(from: i32, value: i32, to: i32, to_value: i32, at: i32) -> i32 {
    let part = i64::from(at) - i64::from(from);
    let change = i64::from(to_value) - i64::from(value);
    (i64::from(value) + part * change / (i64::from(to) - i64::from(from))) as i32
}

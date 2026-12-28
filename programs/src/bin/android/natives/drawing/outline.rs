//! Paths of the app, as outlines that the window library can fill.

use super::Mask;
use crate::machine::object::Object;
use crate::natives::math::sqrt;
use alloc::vec::Vec;
use uno::drawing::{Area, Canvas};
use uno::outline::{self, Step};

/// Moves, turns and stretches points: `x * a + y * b + c`, `x * d + y * e + f`.
pub struct Matrix([f32; 6]);

/// The parts of a path, as `android.graphics.Path` numbers them.
pub const MOVE: u8 = 0;
pub const LINE: u8 = 1;
pub const CURVE: u8 = 2;
pub const DOUBLE_CURVE: u8 = 3;

pub fn round(value: f32) -> i32 {
    // Numbers get cut towards zero, so a large one keeps them positive.
    const FAR: f32 = 65536.0;
    if value > -FAR {
        (value + FAR + 0.5) as i32 - FAR as i32
    } else {
        value as i32
    }
}

impl Matrix {
    pub fn new(array: Object) -> Self {
        let items = array.items::<f32>();
        Self(core::array::from_fn(|place| items[place].get()))
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.0;
        (x * a + y * b + c, x * d + y * e + f)
    }

    /// The same in 1/64 pixels.
    pub fn fine(&self, x: f32, y: f32) -> (i32, i32) {
        let (x, y) = self.apply(x, y);
        let whole = |value: f32| {
            let value = (value * 64.0).clamp(-268_435_456.0, 268_435_456.0);
            (if value < 0.0 {
                value - 0.5
            } else {
                value + 0.5
            }) as i32
        };
        (whole(x), whole(y))
    }

    /// How much larger things get.
    pub fn scale(&self) -> f32 {
        let [a, b, _, d, e, _] = self.0;
        if b == 0.0 && d == 0.0 && a == e && a > 0.0 {
            return a;
        }
        sqrt(f64::from((a * e - b * d).abs())) as f32
    }

    /// Whether everything only gets moved, and larger or smaller the same way.
    pub fn is_straight(&self) -> bool {
        let [a, b, _, d, e, _] = self.0;
        let near = (a - e).abs() < 0.01 * a.abs();
        a > 0.0 && near && b.abs() < 0.001 * a && d.abs() < 0.001 * a
    }

    /// From the pixels of a text that was drawn on its own to where it belongs. The
    /// text is `scale` times as large there, and starts at `start`.
    pub fn for_text(&self, x: f32, y: f32, scale: f32, start: (f32, f32)) -> Self {
        let [a, b, _, d, e, _] = self.0;
        let less = if scale > 0.0 { 1.0 / scale } else { 1.0 };
        let (a, b, d, e) = (a * less, b * less, d * less, e * less);
        let (to_x, to_y) = self.apply(x, y);
        let c = to_x - a * start.0 - b * start.1;
        let f = to_y - d * start.0 - e * start.1;
        Self([a, b, c, d, e, f])
    }

    fn turned_back(&self) -> Option<Self> {
        let [a, b, c, d, e, f] = self.0;
        let size = a * e - b * d;
        if size == 0.0 || !size.is_finite() {
            return None;
        }
        let less = 1.0 / size;
        let (a, b, d, e) = (e * less, -b * less, -d * less, a * less);
        Some(Self([a, b, -(a * c + b * f), d, e, -(d * c + e * f)]))
    }
}

/// How many numbers a part of a path has.
pub fn length(kind: u8) -> usize {
    match kind {
        MOVE | LINE => 2,
        CURVE => 4,
        DOUBLE_CURVE => 6,
        _ => 0,
    }
}

/// A point on a curve with two control points.
pub fn on_curve(points: [(f32, f32); 4], place: f32) -> (f32, f32) {
    let rest = 1.0 - place;
    let shares = [
        rest * rest * rest,
        3.0 * rest * rest * place,
        3.0 * rest * place * place,
        place * place * place,
    ];
    let mut sum = (0.0, 0.0);
    for ((x, y), share) in points.into_iter().zip(shares) {
        sum.0 += x * share;
        sum.1 += y * share;
    }
    sum
}

/// Into how many straight lines a curve has to be cut. `bend` is how far its points
/// are from the middle of their neighbors, in pixels.
pub fn pieces(bend: f32) -> usize {
    (sqrt(f64::from(bend * 6.0)) as usize + 1).min(64)
}

pub fn bend(points: [(f32, f32); 4]) -> f32 {
    let far = |a: f32, b: f32, c: f32| (a - 2.0 * b + c).abs();
    let [a, b, c, d] = points;
    let one = far(a.0, b.0, c.0).max(far(a.1, b.1, c.1));
    one.max(far(b.0, c.0, d.0)).max(far(b.1, c.1, d.1))
}

pub fn steps(kinds: &[u8], points: &[f32], matrix: &Matrix) -> Vec<Step> {
    let mut steps = Vec::with_capacity(kinds.len());
    let mut place = 0;
    let mut last = (0.0, 0.0);
    for &kind in kinds {
        let numbers = &points[place..place + length(kind)];
        place += numbers.len();
        let point = |number: usize| (numbers[2 * number], numbers[2 * number + 1]);
        let fine = |number: usize| matrix.fine(point(number).0, point(number).1);
        match kind {
            MOVE => steps.push(Step::Move(fine(0).0, fine(0).1)),
            LINE => steps.push(Step::Line(fine(0).0, fine(0).1)),
            CURVE => {
                let ((a, b), (x, y)) = (fine(0), fine(1));
                steps.push(Step::Curve(a, b, x, y));
            }
            DOUBLE_CURVE => {
                let all = [last, point(0), point(1), point(2)];
                let all = all.map(|(x, y)| matrix.apply(x, y));
                let count = pieces(bend(all));
                let same = Matrix([1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
                for piece in 1..=count {
                    let (x, y) = on_curve(all, piece as f32 / count as f32);
                    let (x, y) = same.fine(x, y);
                    steps.push(Step::Line(x, y));
                }
            }
            // The next part starts a new ring anyway.
            _ => {}
        }
        if let [.., x, y] = numbers {
            last = (*x, *y);
        }
    }
    steps
}

/// The pixels that something can be in.
pub fn bounds(steps: &[Step]) -> Area {
    let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    let mut add = |x: i32, y: i32| {
        (left, top) = (left.min(x), top.min(y));
        (right, bottom) = (right.max(x), bottom.max(y));
    };
    for step in steps {
        match *step {
            Step::Move(x, y) | Step::Line(x, y) => add(x, y),
            Step::Curve(a, b, x, y) => {
                add(a, b);
                add(x, y);
            }
        }
    }
    if left > right {
        return Area::default();
    }
    let (x, y) = (left >> 6, top >> 6);
    Area::new(x, y, ((right + 63) >> 6) - x, ((bottom + 63) >> 6) - y)
}

pub fn draw(canvas: &mut Canvas, steps: &[Step], has_holes: bool, color: u32, alpha: u32) {
    let steps = steps.iter().copied();
    if has_holes {
        outline::fill_with_holes(canvas, steps, color, alpha);
    } else {
        outline::fill(canvas, steps, color, alpha);
    }
}

pub fn mask(steps: &[Step], has_holes: bool, area: Area) -> Mask {
    let (left, top) = (area.x * 64, area.y * 64);
    let moved = steps.iter().map(|step| match *step {
        Step::Move(x, y) => Step::Move(x - left, y - top),
        Step::Line(x, y) => Step::Line(x - left, y - top),
        Step::Curve(a, b, x, y) => Step::Curve(a - left, b - top, x - left, y - top),
    });
    let moved: Vec<Step> = moved.collect();
    Mask::drawn(area, |canvas| {
        draw(canvas, &moved, has_holes, 0xFF_FFFF, 256);
    })
}

/// Turns a mask, or gives it another size.
pub fn turned(mask: &Mask, matrix: &Matrix, clip: &Area) -> Option<Mask> {
    let (width, height) = (mask.area.width as f32, mask.area.height as f32);
    let corners = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)];
    let corners = corners.map(|(x, y)| matrix.fine(x, y));
    let area = bounds(&corners.map(|(x, y)| Step::Line(x, y))).overlap(clip);
    let back = matrix.turned_back()?;
    if area.is_empty() {
        return None;
    }
    let [a, _, _, d, ..] = back.0.map(|value| (value * 65536.0) as i64);
    let mut covers = Vec::with_capacity(area.width as usize * area.height as usize);
    let at = |x: i64, y: i64| {
        let is_in = x >= 0 && y >= 0 && x < mask.area.width.into() && y < mask.area.height.into();
        if is_in {
            i64::from(mask.covers[(y * i64::from(mask.area.width) + x) as usize])
        } else {
            0
        }
    };
    for row in area.y..area.bottom() {
        let (x, y) = back.apply(area.x as f32 + 0.5, row as f32 + 0.5);
        let (mut x, mut y) = (((x - 0.5) * 65536.0) as i64, ((y - 0.5) * 65536.0) as i64);
        for _ in 0..area.width {
            let (left, top) = (x >> 16, y >> 16);
            let (right_share, low_share) = (x >> 8 & 0xFF, y >> 8 & 0xFF);
            let row = |y: i64| at(left, y) * (256 - right_share) + at(left + 1, y) * right_share;
            let cover = row(top) * (256 - low_share) + row(top + 1) * low_share;
            covers.push((cover >> 16) as u8);
            x += a;
            y += d;
        }
    }
    Some(Mask { area, covers })
}

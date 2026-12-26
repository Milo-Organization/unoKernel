//! Builds the outlines of the status icons, without any memory on the side.

use crate::graphics::drawing::Canvas;
use crate::graphics::outline::{self, Step};

/// Enough for the longest shape, the widened bolt.
const STEPS: usize = 128;
/// One turn in tenths of a degree.
const TURN: i32 = 3600;

/// A shape in hundredths of the units of a drawing.
pub(super) struct Path {
    steps: [Step; STEPS],
    length: usize,
    /// `numerator / denominator` of them make one pixel.
    numerator: i32,
    denominator: i32,
    /// Where the zero of the drawing goes, in 1/64 pixels.
    origin: (i32, i32),
}

/// The sine of an angle in tenths of a degree, times 4096. It is off by less
/// than two thousandths (Bhaskara's formula).
fn sine(angle: i32) -> i32 {
    let angle = angle.rem_euclid(TURN);
    let half = i64::from(angle % (TURN / 2));
    let product = half * (i64::from(TURN / 2) - half);
    let value = (4096 * 4 * product / (4_050_000 - product)) as i32;
    if angle < TURN / 2 { value } else { -value }
}

/// The point at a distance in a direction, with y going down.
fn toward((x, y): (i32, i32), radius: i32, angle: i32) -> (i32, i32) {
    (
        x + radius * sine(angle + TURN / 4) / 4096,
        y + radius * sine(angle) / 4096,
    )
}

fn square_root(value: i64) -> i64 {
    let mut root = value.min(1);
    while (root + 1) * (root + 1) <= value {
        root += 1;
    }
    root
}

impl Path {
    /// `pixels` of the screen stand for `units` of the drawing (in hundredths),
    /// and its zero goes to the pixel `origin`.
    pub fn new(pixels: i32, units: i32, origin: (i32, i32)) -> Self {
        Self {
            steps: [Step::Move(0, 0); STEPS],
            length: 0,
            numerator: pixels * 64,
            denominator: units,
            origin: (
                origin.0.clamp(-0x10_0000, 0x10_0000) * 64,
                origin.1.clamp(-0x10_0000, 0x10_0000) * 64,
            ),
        }
    }

    fn place(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let scaled = |value: i32| value * self.numerator / self.denominator;
        (self.origin.0 + scaled(x), self.origin.1 + scaled(y))
    }

    fn push(&mut self, step: Step) {
        if let Some(free) = self.steps.get_mut(self.length) {
            *free = step;
            self.length += 1;
        }
    }

    pub fn move_to(&mut self, to: (i32, i32)) {
        let (x, y) = self.place(to);
        self.push(Step::Move(x, y));
    }

    pub fn line_to(&mut self, to: (i32, i32)) {
        let (x, y) = self.place(to);
        self.push(Step::Line(x, y));
    }

    /// Part of a circle, clockwise on the screen for a positive sweep. It goes
    /// on from where the path is.
    pub fn arc_to(&mut self, center: (i32, i32), radius: i32, from: i32, sweep: i32) {
        let pieces = (sweep.abs() + 449) / 450;
        for piece in 0..pieces {
            let start = from + sweep * piece / pieces;
            let end = from + sweep * (piece + 1) / pieces;
            let half = (end - start) / 2;
            // The control point is where the tangents of both ends meet.
            let far = radius * 4096 / sine(TURN / 4 - half.abs()).max(1);
            let (a, b) = self.place(toward(center, far, start + half));
            let (x, y) = self.place(toward(center, radius, end));
            self.push(Step::Curve(a, b, x, y));
        }
    }

    pub fn circle(&mut self, center: (i32, i32), radius: i32) {
        self.move_to(toward(center, radius, 0));
        self.arc_to(center, radius, 0, TURN);
    }

    pub fn polygon(&mut self, points: &[(i32, i32)]) {
        let Some((&first, rest)) = points.split_first() else {
            return;
        };
        self.move_to(first);
        for &point in rest {
            self.line_to(point);
        }
    }

    /// A straight line of a width, without ends.
    pub fn thick_line(&mut self, from: (i32, i32), to: (i32, i32), half: i32) {
        let (x, y) = (i64::from(to.0 - from.0), i64::from(to.1 - from.1));
        let length = square_root(x * x + y * y).max(1);
        let normal = (
            (-y * i64::from(half) / length) as i32,
            (x * i64::from(half) / length) as i32,
        );
        let shifted = |p: (i32, i32), side: i32| (p.0 + side * normal.0, p.1 + side * normal.1);
        self.polygon(&[
            shifted(from, -1),
            shifted(to, -1),
            shifted(to, 1),
            shifted(from, 1),
        ]);
    }

    /// A thick part of a circle with round ends.
    pub fn thick_arc(
        &mut self,
        center: (i32, i32),
        radius: i32,
        width: i32,
        from: i32,
        sweep: i32,
    ) {
        let half = width / 2;
        let end = from + sweep;
        self.move_to(toward(center, radius + half, from));
        self.arc_to(center, radius + half, from, sweep);
        self.arc_to(toward(center, radius, end), half, end, TURN / 2);
        self.arc_to(center, radius - half, end, -sweep);
        self.arc_to(
            toward(center, radius, from),
            half,
            from + TURN / 2,
            TURN / 2,
        );
    }

    /// A box with round corners: top left, top right, bottom right, bottom left.
    pub fn round_box(&mut self, from: (i32, i32), to: (i32, i32), radii: [i32; 4]) {
        let [a, b, c, d] = radii;
        self.move_to((from.0 + a, from.1));
        self.line_to((to.0 - b, from.1));
        self.arc_to((to.0 - b, from.1 + b), b, TURN * 3 / 4, TURN / 4);
        self.line_to((to.0, to.1 - c));
        self.arc_to((to.0 - c, to.1 - c), c, 0, TURN / 4);
        self.line_to((from.0 + d, to.1));
        self.arc_to((from.0 + d, to.1 - d), d, TURN / 4, TURN / 4);
        self.line_to((from.0, from.1 + a));
        self.arc_to((from.0 + a, from.1 + a), a, TURN / 2, TURN / 4);
    }
}

impl Canvas<'_> {
    pub(super) fn paint(&mut self, path: &Path, color: u32, alpha: u32) {
        let steps = path.steps[..path.length].iter().copied();
        outline::fill(self, steps, color, alpha);
    }
}

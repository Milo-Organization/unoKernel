//! Soft shapes: scalloped cookies, clovers, flowers and their relatives.
//!
//! Each of them is a circle whose radius changes a little with the angle. So any
//! one can turn into any other one, by mixing their radii.

use super::drawing::Canvas;
use super::outline::{self, Step};

/// Shapes around a middle. All of them stay inside of the circle with the radius
/// that they are drawn with, and have a bump or a corner at the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Circle,
    /// Soft waves, this many of them.
    Cookie(u8),
    /// Four round leaves.
    Clover,
    /// Like a cookie, with deeper petals.
    Flower(u8),
    /// Five very round corners.
    Pentagon,
    /// Many small soft points.
    Burst(u8),
}

/// A full turn, in the unit that angles have in here.
const TURN: i64 = 1 << 16;
/// One, for radii and sines.
const ONE: i64 = 1 << 16;
/// How many curves an outline has at least and at most.
const LEAST_PIECES: usize = 96;
const MOST_PIECES: usize = 240;

/// The sine of the first quarter of a turn, worked out while compiling.
const SINES: [i32; 257] = {
    let mut table = [0; 257];
    let mut i = 0;
    while i < table.len() {
        let angle = i as f64 * core::f64::consts::FRAC_PI_2 / 256.0;
        let (mut term, mut sum, mut n) = (angle, angle, 1);
        while n < 8 {
            term *= -angle * angle / ((2 * n) * (2 * n + 1)) as f64;
            sum += term;
            n += 1;
        }
        table[i] = (sum * ONE as f64 + 0.5) as i32;
        i += 1;
    }
    table
};

fn sine(angle: i64) -> i64 {
    let angle = angle.rem_euclid(TURN);
    let quarter = TURN / 4;
    // Falling quarters are the rising one backwards.
    let within = angle % quarter;
    let place = if angle / quarter % 2 == 1 {
        quarter - within
    } else {
        within
    };
    let (step, rest) = ((place / 64) as usize, place % 64);
    let from = i64::from(SINES[step]);
    let to = i64::from(SINES[(step + 1).min(256)]);
    let value = from + (to - from) * rest / 64;
    if angle < TURN / 2 { value } else { -value }
}

fn cosine(angle: i64) -> i64 {
    sine(angle + TURN / 4)
}

/// How a radius changes on the way around: a wave with so many bumps, and one
/// with twice as many that makes them sharper or flatter.
struct Waves {
    bumps: i64,
    wave: i64,
    double: i64,
}

impl Waves {
    fn of(shape: Shape) -> Self {
        let many = |bumps: u8| i64::from(bumps.clamp(3, 32));
        let waves = |bumps, wave, double| Self {
            bumps,
            wave,
            double,
        };
        match shape {
            Shape::Circle => waves(0, 0, 0),
            Shape::Cookie(bumps) => {
                let bumps = many(bumps);
                waves(bumps, (ONE * 62 / 100 / bumps).clamp(2600, 7200), 0)
            }
            Shape::Clover => waves(4, 11_800, -2300),
            Shape::Flower(bumps) => {
                let bumps = many(bumps);
                let wave = (ONE * 11 / 10 / bumps).clamp(6000, 11_000);
                waves(bumps, wave, -wave / 6)
            }
            Shape::Pentagon => waves(5, 3000, 0),
            Shape::Burst(bumps) => {
                let bumps = many(bumps);
                let wave = (ONE / bumps).clamp(3600, 6500);
                waves(bumps, wave, wave / 6)
            }
        }
    }

    /// The radius at an angle, where `ONE` is the one at the top, which is the
    /// largest.
    fn radius(&self, angle: i64) -> i64 {
        let changed = ONE * ONE
            + self.wave * cosine(angle * self.bumps)
            + self.double * cosine(angle * self.bumps * 2);
        changed / (ONE + self.wave + self.double)
    }

    fn pieces(&self) -> usize {
        (self.bumps as usize * 12).clamp(LEAST_PIECES, MOST_PIECES)
    }
}

/// The most points that `Shape::points` gives.
pub const MOST_POINTS: usize = MOST_PIECES;

impl Shape {
    /// How far the outline reaches in a direction, where 65536 is the radius
    /// that it is drawn with. `angle` is in 1/4096 of a full turn, clockwise
    /// from the top, for a shape that is not turned.
    pub fn reach(self, angle: i32) -> i32 {
        let angle = i64::from(angle.rem_euclid(4096)) * (TURN / 4096);
        Waves::of(self).radius(angle) as i32
    }

    /// Points around the outline of the shape with its middle at (0, 0), for
    /// those who want to stretch or bend it before `curves` draws it. The
    /// radius and the points are in 1/64 pixels. Returns how many there are.
    pub fn points(self, radius: i32, turn: i32, points: &mut [(i32, i32); MOST_POINTS]) -> usize {
        let waves = Waves::of(self);
        let count = waves.pieces();
        let radius = i64::from(radius.clamp(0, 1 << 20));
        let turn = i64::from(turn.rem_euclid(4096)) * (TURN / 4096);
        for (i, point) in points[..count].iter_mut().enumerate() {
            let angle = i as i64 * TURN / count as i64;
            let length = radius * waves.radius(angle) / ONE;
            *point = (
                (length * sine(angle + turn) / ONE) as i32,
                (-length * cosine(angle + turn) / ONE) as i32,
            );
        }
        count
    }
}

/// The smooth outline through points that go around once, in 1/64 pixels, for
/// `outline::fill`. It goes from the middle of one side to the middle of the
/// next, bent by the point between them. Such curves meet without a kink.
pub fn curves(points: &[(i32, i32)]) -> impl Iterator<Item = Step> + Clone + '_ {
    let count = points.len();
    let between = move |i: usize| {
        let (one, two) = (points[i % count], points[(i + 1) % count]);
        ((one.0 + two.0) / 2, (one.1 + two.1) / 2)
    };
    let start = (count > 0).then(|| {
        let (x, y) = between(count - 1);
        Step::Move(x, y)
    });
    start.into_iter().chain((0..count).map(move |i| {
        let end = between(i);
        Step::Curve(points[i].0, points[i].1, end.0, end.1)
    }))
}

impl Canvas<'_> {
    /// A shape around a middle. `turn` is in 1/4096 of a full turn, clockwise.
    /// `alpha` is 0..=256.
    pub fn shape(
        &mut self,
        center: (i32, i32),
        radius: i32,
        shape: Shape,
        turn: i32,
        color: u32,
        alpha: u32,
    ) {
        if shape == Shape::Circle {
            self.circle(center.0, center.1, radius, color, alpha);
        } else {
            self.shape_between(center, radius, shape, shape, 0, turn, color, alpha);
        }
    }

    /// On the way from one shape to another, where `part` goes from 0 to 256.
    #[allow(clippy::too_many_arguments)]
    pub fn shape_between(
        &mut self,
        center: (i32, i32),
        radius: i32,
        from: Shape,
        to: Shape,
        part: i32,
        turn: i32,
        color: u32,
        alpha: u32,
    ) {
        if radius <= 0 {
            return;
        }
        let radius = i64::from(radius.min(1 << 14)) * 64;
        let middle = |place: i32| i64::from(place.clamp(-(1 << 20), 1 << 20)) * 64;
        let (center_x, center_y) = (middle(center.0), middle(center.1));
        let turn = i64::from(turn.rem_euclid(4096)) * (TURN / 4096);
        let part = i64::from(part.clamp(0, 256));
        let (from, to) = (Waves::of(from), Waves::of(to));
        let count = from.pieces().max(to.pieces());

        let mut points = [(0, 0); MOST_PIECES];
        let points = &mut points[..count];
        for (i, point) in points.iter_mut().enumerate() {
            let angle = i as i64 * TURN / count as i64;
            let mixed = (from.radius(angle) * (256 - part) + to.radius(angle) * part) / 256;
            let length = radius * mixed / ONE;
            *point = (
                (center_x + length * sine(angle + turn) / ONE) as i32,
                (center_y - length * cosine(angle + turn) / ONE) as i32,
            );
        }
        outline::fill(self, curves(points), color, alpha);
    }
}

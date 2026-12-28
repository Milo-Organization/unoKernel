//! Lines along a path, with a width, corners, ends and gaps.
//!
//! Every straight part becomes a ring of its own, and so do corners and ends. They all
//! go around the same way, so where they overlap nothing is missing.

use super::outline::{self, CURVE, DOUBLE_CURVE, LINE, MOVE, Matrix};
use crate::natives::math::{cos, sin, sqrt};
use alloc::vec::Vec;
use uno::outline::Step;

type Point = (f32, f32);

/// How lines look, from the array that a paint makes.
pub struct Lines {
    /// Half of the width.
    half: f32,
    has_round_ends: bool,
    has_square_ends: bool,
    /// 0 for pointed corners, 1 for round ones, and 2 for flat ones.
    corners: u8,
    /// How long a point can get, in widths.
    longest: f32,
    /// How long lines and gaps are, in turns.
    gaps: Vec<f32>,
    /// Where in there a path starts.
    start: f32,
    /// How many points a circle needs.
    points: usize,
}

impl Lines {
    pub fn new(numbers: &[f32], matrix: &Matrix) -> Self {
        let scale = matrix.scale().max(0.0001);
        // The thinnest line is one pixel wide.
        let half = (numbers[0] / 2.0).max(0.5 / scale);
        let radius = half * scale;
        Self {
            half,
            has_round_ends: numbers[1] == 1.0,
            has_square_ends: numbers[1] == 2.0,
            corners: numbers[2] as u8,
            longest: numbers[3].max(1.0),
            gaps: numbers[5..].to_vec(),
            start: numbers[4],
            points: (sqrt(f64::from(radius)) * 5.0) as usize + 6,
        }
    }
}

/// Points that follow each other. A curve has many, and does not need corners there.
#[derive(Default)]
struct Chain {
    points: Vec<(Point, bool)>,
    is_closed: bool,
}

impl Chain {
    fn add(&mut self, point: Point, is_corner: bool) {
        if self.points.last().is_none_or(|last| last.0 != point) {
            self.points.push((point, is_corner));
        }
    }
}

fn chains(kinds: &[u8], points: &[f32], scale: f32) -> Vec<Chain> {
    let mut chains: Vec<Chain> = Vec::new();
    let (mut place, mut last, mut first) = (0, (0.0, 0.0), (0.0, 0.0));
    for &kind in kinds {
        let numbers = &points[place..place + outline::length(kind)];
        place += numbers.len();
        let point = |number: usize| (numbers[2 * number], numbers[2 * number + 1]);
        if kind == MOVE {
            (last, first) = (point(0), point(0));
            chains.push(Chain {
                points: alloc::vec![(last, true)],
                is_closed: false,
            });
            continue;
        }
        if chains.last().is_none_or(|chain| chain.is_closed) {
            chains.push(Chain {
                points: alloc::vec![(first, true)],
                is_closed: false,
            });
        }
        let Some(chain) = chains.last_mut() else {
            continue;
        };
        let all = match kind {
            LINE => {
                last = point(0);
                chain.add(last, true);
                continue;
            }
            CURVE => {
                let part = |from: Point, to: Point| {
                    let share = 2.0 / 3.0;
                    (
                        from.0 + (to.0 - from.0) * share,
                        from.1 + (to.1 - from.1) * share,
                    )
                };
                [
                    last,
                    part(last, point(0)),
                    part(point(1), point(0)),
                    point(1),
                ]
            }
            DOUBLE_CURVE => [last, point(0), point(1), point(2)],
            _ => {
                chain.is_closed = true;
                if chain.points.len() > 1 && chain.points.last().map(|last| last.0) == Some(first) {
                    chain.points.pop();
                }
                last = first;
                continue;
            }
        };
        let count = outline::pieces(outline::bend(all) * scale) + 1;
        for piece in 1..=count {
            let place = piece as f32 / count as f32;
            chain.add(outline::on_curve(all, place), piece == count);
        }
        last = all[3];
    }
    chains
}

fn distance(one: Point, two: Point) -> f32 {
    let (x, y) = (two.0 - one.0, two.1 - one.1);
    sqrt(f64::from(x * x + y * y)) as f32
}

/// Cuts a chain into the parts between the gaps.
fn cut(chain: Chain, lines: &Lines, cuts: &mut Vec<Chain>) {
    let total: f32 = lines.gaps.iter().sum();
    if lines.gaps.len() < 2 || total <= 0.0 || !total.is_finite() {
        cuts.push(chain);
        return;
    }
    let mut points = chain.points;
    if chain.is_closed
        && let Some(&first) = points.first()
    {
        points.push(first);
    }
    let (mut number, mut left) = (0, lines.start % total);
    if left < 0.0 {
        left += total;
    }
    while left >= lines.gaps[number] {
        left -= lines.gaps[number];
        number = (number + 1) % lines.gaps.len();
    }
    let mut left = lines.gaps[number] - left;
    let mut current = Chain::default();
    for pair in points.windows(2) {
        let (mut from, (to, is_corner)) = (pair[0].0, pair[1]);
        let mut length = distance(from, to);
        // Far too many of them would take forever.
        if length / total > 10_000.0 {
            continue;
        }
        while length > 0.0 {
            let is_line = number % 2 == 0;
            if is_line && current.points.is_empty() {
                current.add(from, true);
            }
            if left > length {
                left -= length;
                if is_line {
                    current.add(to, is_corner);
                }
                break;
            }
            let share = left / length;
            from = (
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
            );
            length -= left;
            if is_line {
                current.add(from, true);
                cuts.push(core::mem::take(&mut current));
            }
            number = (number + 1) % lines.gaps.len();
            left = lines.gaps[number].max(0.001);
        }
    }
    if !current.points.is_empty() {
        cuts.push(current);
    }
}

struct Rings<'a> {
    steps: Vec<Step>,
    matrix: &'a Matrix,
}

impl Rings<'_> {
    /// Adds a ring, in the direction that all of them have.
    fn add(&mut self, points: &[Point]) {
        let mut size = 0.0;
        for (place, one) in points.iter().enumerate() {
            let two = points[(place + 1) % points.len()];
            size += one.0 * two.1 - two.0 * one.1;
        }
        let mut add = |place: usize, point: Point| {
            let (x, y) = self.matrix.fine(point.0, point.1);
            self.steps.push(if place == 0 {
                Step::Move(x, y)
            } else {
                Step::Line(x, y)
            });
        };
        if size < 0.0 {
            let points = points.iter().rev().enumerate();
            points.for_each(|(place, &point)| add(place, point));
        } else {
            let points = points.iter().enumerate();
            points.for_each(|(place, &point)| add(place, point));
        }
    }

    fn circle(&mut self, middle: Point, lines: &Lines) {
        let points: Vec<Point> = (0..lines.points)
            .map(|place| {
                let angle = place as f64 * core::f64::consts::TAU / lines.points as f64;
                let (x, y) = (cos(angle) as f32, sin(angle) as f32);
                (middle.0 + x * lines.half, middle.1 + y * lines.half)
            })
            .collect();
        self.add(&points);
    }

    /// Fills the gap on the outer side where two lines meet.
    fn corner(&mut self, at: Point, before: Point, after: Point, is_corner: bool, lines: &Lines) {
        let turn = before.0 * after.1 - before.1 * after.0;
        let along = before.0 * after.0 + before.1 * after.1;
        if turn.abs() < 0.0001 && along > 0.0 {
            return;
        }
        if is_corner && lines.corners == 1 {
            self.circle(at, lines);
            return;
        }
        let side = if turn > 0.0 { -lines.half } else { lines.half };
        let one = (at.0 - before.1 * side, at.1 + before.0 * side);
        let two = (at.0 - after.1 * side, at.1 + after.0 * side);
        // The point is this many half widths away from the middle.
        let half_turn = f64::from((1.0 + along) / 2.0);
        let far = if half_turn > 0.0 {
            1.0 / sqrt(half_turn) as f32
        } else {
            f32::MAX
        };
        if (is_corner && lines.corners == 2) || far > lines.longest {
            self.add(&[at, one, two]);
            return;
        }
        let (x, y) = (-(before.1 + after.1) * side, (before.0 + after.0) * side);
        let less = 1.0 / (1.0 + along);
        self.add(&[at, one, (at.0 + x * less, at.1 + y * less), two]);
    }
}

/// The outline of lines along a path.
pub fn around(kinds: &[u8], points: &[f32], matrix: &Matrix, lines: &Lines) -> Vec<Step> {
    let mut cuts = Vec::new();
    for chain in chains(kinds, points, matrix.scale()) {
        cut(chain, lines, &mut cuts);
    }
    let mut rings = Rings {
        steps: Vec::new(),
        matrix,
    };
    let half = lines.half;
    for chain in &cuts {
        let points = &chain.points;
        let count = points.len();
        if count == 1 {
            let (x, y) = points[0].0;
            if lines.has_round_ends {
                rings.circle((x, y), lines);
            } else if lines.has_square_ends {
                let (left, right, top, bottom) = (x - half, x + half, y - half, y + half);
                rings.add(&[(left, top), (right, top), (right, bottom), (left, bottom)]);
            }
            continue;
        }
        let parts = if chain.is_closed { count } else { count - 1 };
        // The direction of each part, one long.
        let directions: Vec<Point> = (0..parts)
            .map(|place| {
                let (from, to) = (points[place].0, points[(place + 1) % count].0);
                let less = 1.0 / distance(from, to).max(f32::MIN_POSITIVE);
                ((to.0 - from.0) * less, (to.1 - from.1) * less)
            })
            .collect();
        for (place, &(x, y)) in directions.iter().enumerate() {
            let (mut from, mut to) = (points[place].0, points[(place + 1) % count].0);
            if lines.has_square_ends && !chain.is_closed {
                if place == 0 {
                    from = (from.0 - x * half, from.1 - y * half);
                }
                if place == parts - 1 {
                    to = (to.0 + x * half, to.1 + y * half);
                }
            }
            let (side_x, side_y) = (-y * half, x * half);
            rings.add(&[
                (from.0 + side_x, from.1 + side_y),
                (to.0 + side_x, to.1 + side_y),
                (to.0 - side_x, to.1 - side_y),
                (from.0 - side_x, from.1 - side_y),
            ]);
            if place > 0 || chain.is_closed {
                let before = directions[(place + parts - 1) % parts];
                let (at, is_corner) = points[place];
                rings.corner(at, before, (x, y), is_corner, lines);
            }
        }
        if lines.has_round_ends && !chain.is_closed {
            rings.circle(points[0].0, lines);
            rings.circle(points[count - 1].0, lines);
        }
    }
    rings.steps
}

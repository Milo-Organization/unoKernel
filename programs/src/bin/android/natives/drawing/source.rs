//! Where the color of each pixel comes from: one color, a gradient, or a picture.
//!
//! `android.graphics.Paint` describes it with an array of numbers. What was a number
//! with a point before has the same bits in there.

use super::blend::{blend, multiplied, scale};
use crate::machine::object::Object;
use crate::natives::math::atan2;
use core::cell::Cell;

/// How many colors a gradient has.
const COLORS: usize = 256;
/// Places in a gradient and in pictures have this many bits behind the point.
const BITS: u32 = 16;

pub enum Source {
    /// Multiplied with its alpha.
    Color(u32),
    Gradient(alloc::boxed::Box<Gradient>),
    Picture(Picture),
}

/// Changes every color.
enum Filter {
    None,
    /// Mixes one color with all others.
    Tint(u32, u8),
    /// Four lines with five numbers, each times 256.
    Matrix([i32; 20]),
}

enum Shape {
    Straight,
    Round,
    /// Around a point, like the hand of a clock.
    Turning,
}

pub struct Gradient {
    shape: Shape,
    colors: [u32; COLORS],
    tile: i32,
    /// From a pixel to where it is in the gradient. Round ones have their middle at
    /// zero and are one large, straight ones go from zero to one along the first number.
    place: [f32; 6],
}

pub struct Picture {
    pixels: &'static [Cell<u32>],
    size: (i64, i64),
    tiles: (i32, i32),
    is_smooth: bool,
    alpha: u32,
    place: [f32; 6],
    filter: Filter,
}

impl Filter {
    fn new(array: Object) -> Self {
        let Some(array) = array.some() else {
            return Self::None;
        };
        let items = array.items::<i32>();
        if items[0].get() == 1 {
            return Self::Tint(multiplied(items[1].get() as u32), items[2].get() as u8);
        }
        Self::Matrix(core::array::from_fn(|place| {
            let number = f32::from_bits(items[1 + place].get() as u32);
            // The last one of each line gets added, and is no share.
            (number * 256.0) as i32
        }))
    }

    fn apply(&self, color: u32) -> u32 {
        match self {
            Self::None => color,
            &Self::Tint(tint, mode) => blend(mode, tint, color),
            Self::Matrix(lines) => {
                let [alpha, red, green, blue] = super::blend::divided(color).to_be_bytes();
                let parts = [red, green, blue, alpha].map(i32::from);
                let mut result = [0; 4];
                for (line, result) in lines.as_chunks::<5>().0.iter().zip(&mut result) {
                    let sum: i32 = parts
                        .iter()
                        .zip(line)
                        .map(|(part, share)| part * share)
                        .sum();
                    *result = ((sum + line[4]) >> 8).clamp(0, 255) as u8;
                }
                let [red, green, blue, alpha] = result;
                multiplied(u32::from_be_bytes([alpha, red, green, blue]))
            }
        }
    }
}

/// Where something is that goes on behind its end. Nothing if it does not.
fn tiled(place: i64, size: i64, tile: i32) -> Option<i64> {
    if (0..size).contains(&place) {
        return Some(place);
    }
    match tile {
        0 => Some(place.clamp(0, size - 1)),
        1 => Some(place.rem_euclid(size)),
        2 => {
            let both = place.rem_euclid(2 * size);
            Some(both.min(2 * size - 1 - both))
        }
        _ => None,
    }
}

impl Source {
    pub fn new(array: Object, picture: Object, filter: Object) -> Self {
        let items = array.items::<i32>();
        let int = |place: usize| items[place].get();
        let real = |place: usize| f32::from_bits(int(place) as u32);
        let filter = Filter::new(filter);
        if int(0) == 0 {
            return Self::Color(filter.apply(multiplied(int(1) as u32)));
        }
        let place = core::array::from_fn(|number| real(4 + number));
        let alpha = int(1) as u32;
        if int(0) == 4 {
            return Self::Picture(Picture {
                pixels: picture.items(),
                size: (int(10).into(), int(11).into()),
                tiles: (int(2), int(3)),
                is_smooth: int(12) != 0,
                alpha,
                place,
                filter,
            });
        }
        let ends = [real(10), real(11), real(12), real(13)];
        let count = int(14) as usize;
        let (shape, place) = Gradient::shape(int(0), ends, place);
        let mut colors = [0; COLORS];
        let mut next = 0;
        for (number, color) in colors.iter_mut().enumerate() {
            let at = number as f32 / (COLORS - 1) as f32;
            while next < count && real(15 + count + next) <= at {
                next += 1;
            }
            let get = |stop: usize| multiplied(int(15 + stop) as u32);
            let mixed = if next == 0 {
                get(0)
            } else if next == count {
                get(count - 1)
            } else {
                let (from, to) = (real(14 + count + next), real(15 + count + next));
                let share = ((at - from) / (to - from) * 255.0) as u32;
                scale(get(next - 1), 255 - share) + scale(get(next), share)
            };
            *color = filter.apply(scale(mixed, alpha));
        }
        Self::Gradient(alloc::boxed::Box::new(Gradient {
            shape,
            colors,
            tile: int(2),
            place,
        }))
    }

    /// The colors of some pixels that are next to each other.
    pub fn row(&self, x: i32, y: i32, colors: &mut [u32]) {
        match self {
            Self::Color(color) => colors.fill(*color),
            Self::Gradient(gradient) => gradient.row(x, y, colors),
            Self::Picture(picture) => picture.row(x, y, colors),
        }
    }
}

/// The place of the middle of a pixel, and how far the next one is from there.
fn start(place: &[f32; 6], x: i32, y: i32) -> [i64; 4] {
    let [a, b, c, d, e, f] = place;
    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
    let whole = |value: f32| (value * (1 << BITS) as f32) as i64;
    [
        whole(x * a + y * b + c),
        whole(x * d + y * e + f),
        whole(*a),
        whole(*d),
    ]
}

impl Gradient {
    /// Puts what the app says about the form into the matrix.
    fn shape(kind: i32, ends: [f32; 4], place: [f32; 6]) -> (Shape, [f32; 6]) {
        let [a, b, c, d, e, f] = place;
        let [x, y, more, other] = ends;
        let (shape, less) = match kind {
            1 => {
                let (width, height) = (more - x, other - y);
                let length = (width * width + height * height).max(f32::MIN_POSITIVE);
                let (width, height) = (width / length, height / length);
                // Only how far a pixel is along the line matters.
                let along = [
                    a * width + d * height,
                    b * width + e * height,
                    (c - x) * width + (f - y) * height,
                ];
                return (
                    Shape::Straight,
                    [along[0], along[1], along[2], 0.0, 0.0, 0.0],
                );
            }
            2 => (Shape::Round, 1.0 / more.max(f32::MIN_POSITIVE)),
            _ => (Shape::Turning, 1.0),
        };
        let moved = [a, b, c - x, d, e, f - y];
        (shape, moved.map(|value| value * less))
    }

    fn row(&self, x: i32, y: i32, colors: &mut [u32]) {
        let [mut x, mut y, step_x, step_y] = start(&self.place, x, y);
        for color in colors {
            let place = match self.shape {
                Shape::Straight => x,
                Shape::Round => {
                    let far = x.unsigned_abs().min(1 << 31);
                    let deep = y.unsigned_abs().min(1 << 31);
                    (far * far + deep * deep).isqrt() as i64
                }
                Shape::Turning => {
                    let turn = atan2(y as f64, x as f64) / core::f64::consts::TAU;
                    let turn = if turn < 0.0 { turn + 1.0 } else { turn };
                    (turn * f64::from(1 << BITS)) as i64
                }
            };
            let place = (place * (COLORS as i64 - 1)) >> BITS;
            let found = tiled(place, COLORS as i64, self.tile);
            *color = found.map_or(0, |place| self.colors[place as usize]);
            x += step_x;
            y += step_y;
        }
    }
}

impl Picture {
    fn get(&self, x: i64, y: i64) -> u32 {
        let x = tiled(x, self.size.0, self.tiles.0);
        let y = tiled(y, self.size.1, self.tiles.1);
        x.zip(y).map_or(0, |(x, y)| {
            self.pixels[(y * self.size.0 + x) as usize].get()
        })
    }

    fn row(&self, x: i32, y: i32, colors: &mut [u32]) {
        let [mut x, mut y, step_x, step_y] = start(&self.place, x, y);
        const ONE: i64 = 1 << BITS;
        // Pixels that fit exactly need no mixing.
        let is_off = |place: i64| (place - ONE / 2).rem_euclid(ONE).abs_diff(ONE / 2) < 32_000;
        let is_whole = step_x == ONE && step_y == 0 && !is_off(x) && !is_off(y);
        if self.is_smooth && !is_whole {
            (x, y) = (x - ONE / 2, y - ONE / 2);
        }
        for color in colors {
            let (left, top) = (x >> BITS, y >> BITS);
            let mut found = self.get(left, top);
            if self.is_smooth && !is_whole {
                let (right, low) = ((x >> 8 & 0xFF) as u32, (y >> 8 & 0xFF) as u32);
                let mix = |one: u32, two: u32, share: u32| {
                    if share == 0 {
                        one
                    } else {
                        scale(one, 255 - share) + scale(two, share)
                    }
                };
                found = mix(found, self.get(left + 1, top), right);
                if low != 0 {
                    let below = mix(self.get(left, top + 1), self.get(left + 1, top + 1), right);
                    found = mix(found, below, low);
                }
            }
            *color = scale(self.filter.apply(found), self.alpha);
            x += step_x;
            y += step_y;
        }
    }
}

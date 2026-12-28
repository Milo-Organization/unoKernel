//! Draws for `uno.Raster`, which the class for canvases uses.
//!
//! Pictures of the app are arrays with one number per pixel, where the colors are
//! already multiplied with their alpha. A shape first becomes a mask, which says how
//! much of each pixel it covers. Then every pixel mixes with a color, a gradient or
//! another picture.
//!
//! - `outline` makes masks for shapes, and `stroke` for lines around them.
//! - `source` knows the color for each pixel.
//! - `blend` mixes two colors.

mod blend;
mod outline;
mod source;
mod stroke;

use super::nothing;
use crate::machine::object::Object;
use crate::machine::threads::{Args, Thread};
use crate::machine::{Native, Outcome, text};
use alloc::string::String;
use alloc::vec::Vec;
pub use blend::multiplied;
pub use outline::Matrix;
use source::Source;
use uno::drawing::{Area, Canvas};
use uno::text::{Font, Style};

pub fn find(class: &str, name: &str) -> Option<Native> {
    let native: Native = match (class, name) {
        ("uno/Raster", "fill") => fill,
        ("uno/Raster", "box") => fill_box,
        ("uno/Raster", "text") => write,
        ("uno/Raster", "cover") => cover,
        ("uno/Raster", "shadow") => shadow,
        ("uno/Raster", "halve") => halve,
        _ => return None,
    };
    Some(native)
}

/// Where to draw, as the array that a canvas has for that.
struct Target {
    pixels: Object,
    width: i32,
    clip: Area,
    mode: u8,
    /// How far edges get blurred, in pixels.
    soft: i32,
    /// Only what this covers gets drawn.
    limit: Option<(Object, Area)>,
    flags: i32,
}

/// Rings inside of others are holes.
const HOLES: i32 = 1;
/// There is nothing below the picture that could shine through.
const SOLID: i32 = 2;

impl Target {
    fn new(pixels: Object, state: Object, limit: Object) -> Self {
        let state = state.items::<i32>();
        let get = |place: usize| state[place].get();
        let area = |x: i32, y, right: i32, bottom: i32| Area::new(x, y, right - x, bottom - y);
        let width = get(0).max(1);
        let all = Area::new(0, 0, width, pixels.length() as i32 / width);
        let limit = limit.some().map(|limit| {
            let width = get(9).max(1);
            let height = limit.length() as i32 / width;
            (limit, Area::new(get(7), get(8), width, height))
        });
        let mut clip = area(get(1), get(2), get(3), get(4)).overlap(&all);
        if let Some((_, area)) = &limit {
            clip = clip.overlap(area);
        }
        Self {
            pixels,
            width,
            clip,
            mode: get(5) as u8,
            soft: get(6),
            limit,
            flags: get(10),
        }
    }

    /// Whether a color can go right to the pixels, which is a lot faster.
    fn is_simple(&self) -> bool {
        self.flags & SOLID != 0
            && self.limit.is_none()
            && self.soft == 0
            && self.mode == blend::OVER
    }

    fn with_canvas<T>(&self, action: impl FnOnce(&mut Canvas) -> T) -> T {
        self.pixels.with_items::<u32, _>(|pixels| {
            let height = pixels.len() as u32 / self.width as u32;
            let mut canvas = Canvas::new(pixels, self.width as u32, height);
            canvas.clip = self.clip;
            action(&mut canvas)
        })
    }

    /// Colors the pixels that a mask covers.
    fn paint(&self, mut mask: Mask, source: &Source) {
        if self.soft > 0 {
            mask.blur(self.soft);
        }
        let area = mask.area.overlap(&self.clip);
        if area.is_empty() {
            return;
        }
        let mut colors = alloc::vec![0; area.width as usize];
        let pixels = self.pixels.items::<u32>();
        let solid = if self.flags & SOLID != 0 {
            0xFF << 24
        } else {
            0
        };
        for y in area.y..area.bottom() {
            source.row(area.x, y, &mut colors);
            let covers = mask.row(y, area.x);
            let start = y as usize * self.width as usize + area.x as usize;
            let limit = self.limit.as_ref().map(|(limit, place)| {
                let start = (y - place.y) * place.width + area.x - place.x;
                &limit.items::<u8>()[start as usize..]
            });
            for (column, &color) in colors.iter().enumerate() {
                let mut cover = u32::from(covers[column]);
                if let Some(limit) = limit {
                    cover = blend::times(cover, limit[column].get().into());
                }
                if cover > 0 {
                    let pixel = &pixels[start + column];
                    pixel.set(blend::mix(self.mode, color, pixel.get() | solid, cover));
                }
            }
        }
    }
}

/// How much of each pixel something covers, from 0 to 255.
pub struct Mask {
    area: Area,
    covers: Vec<u8>,
}

impl Mask {
    /// Lets something draw in white on black, and takes the brightness as the cover.
    fn drawn(area: Area, action: impl FnOnce(&mut Canvas)) -> Self {
        let count = area.width as usize * area.height as usize;
        let mut pixels = alloc::vec![0; count];
        let mut canvas = Canvas::new(&mut pixels, area.width as u32, area.height as u32);
        action(&mut canvas);
        Self {
            area,
            covers: pixels.into_iter().map(|pixel| pixel as u8).collect(),
        }
    }

    fn row(&self, y: i32, x: i32) -> &[u8] {
        let start = (y - self.area.y) * self.area.width + x - self.area.x;
        &self.covers[start as usize..]
    }

    /// Blurs with three boxes, which is close to a bell curve.
    fn blur(&mut self, distance: i32) {
        let reach = (distance / 2).max(1) as usize;
        let (width, height) = (self.area.width as usize, self.area.height as usize);
        let mut line = Vec::new();
        for _ in 0..3 {
            for row in 0..height {
                blur_line(&mut self.covers, row * width, 1, width, reach, &mut line);
            }
            for column in 0..width {
                blur_line(&mut self.covers, column, width, height, reach, &mut line);
            }
        }
    }
}

fn blur_line(
    covers: &mut [u8],
    start: usize,
    step: usize,
    count: usize,
    reach: usize,
    line: &mut Vec<u32>,
) {
    line.clear();
    line.push(0);
    let mut sum = 0;
    for place in 0..count {
        sum += u32::from(covers[start + place * step]);
        line.push(sum);
    }
    let size = 2 * reach as u32 + 1;
    for place in 0..count {
        let (from, to) = (place.saturating_sub(reach), (place + reach + 1).min(count));
        covers[start + place * step] = ((line[to] - line[from]) / size) as u8;
    }
}

fn floats(array: Object) -> Vec<f32> {
    array.with_items::<f32, _>(|items| items.to_vec())
}

/// Fills a path, or draws lines along it.
fn fill(_: &Thread, args: Args) -> Outcome {
    let target = Target::new(args.object(0), args.object(1), args.object(2));
    let matrix = Matrix::new(args.object(6));
    let source = Source::new(args.object(8), args.object(9), args.object(10));
    let kinds = args
        .object(3)
        .with_items::<u8, _>(|kinds| kinds[..args.int(4) as usize].to_vec());
    let points = floats(args.object(5));
    let (steps, has_holes) = match args.object(7).some() {
        Some(lines) => {
            let lines = stroke::Lines::new(&floats(lines), &matrix);
            (stroke::around(&kinds, &points, &matrix, &lines), false)
        }
        None => (
            outline::steps(&kinds, &points, &matrix),
            target.flags & HOLES != 0,
        ),
    };
    if let (true, Source::Color(color)) = (target.is_simple(), &source) {
        let (color, alpha) = blend::split(*color);
        target.with_canvas(|canvas| outline::draw(canvas, &steps, has_holes, color, alpha));
        return nothing();
    }
    let reach = target.soft * 2;
    let clip = target.clip.inside(-reach);
    let area = outline::bounds(&steps).inside(-reach).overlap(&clip);
    if !area.is_empty() {
        target.paint(outline::mask(&steps, has_holes, area), &source);
    }
    nothing()
}

/// Fills an area with whole pixels.
fn fill_box(_: &Thread, args: Args) -> Outcome {
    let target = Target::new(args.object(0), args.object(1), args.object(2));
    let (x, y) = (args.int(3), args.int(4));
    let area = Area::new(x, y, args.int(5) - x, args.int(6) - y).overlap(&target.clip);
    let source = Source::new(args.object(7), args.object(8), args.object(9));
    if area.is_empty() {
        return nothing();
    }
    if let (true, Source::Color(color)) = (target.is_simple(), &source) {
        let (color, alpha) = blend::split(*color);
        target.with_canvas(|canvas| match alpha {
            256 => canvas.fill(area, color),
            _ => canvas.shade(area, color, alpha),
        });
        return nothing();
    }
    let covers = alloc::vec![255; area.width as usize * area.height as usize];
    let mut whole = target;
    whole.soft = 0;
    whole.paint(Mask { area, covers }, &source);
    nothing()
}

/// The mask of a path, for canvases that only draw inside of it.
fn cover(thread: &Thread, args: Args) -> Outcome {
    let kinds = args
        .object(0)
        .with_items::<u8, _>(|kinds| kinds[..args.int(1) as usize].to_vec());
    let steps = outline::steps(
        &kinds,
        &floats(args.object(2)),
        &Matrix::new(args.object(3)),
    );
    let (x, y) = (args.int(5), args.int(6));
    let area = Area::new(x, y, args.int(7) - x, args.int(8) - y);
    let mut mask = outline::mask(&steps, args.flag(4), area);
    if let Some(old) = args.object(9).some() {
        let covers = mask.covers.iter_mut().zip(old.items::<u8>());
        covers.for_each(|(cover, old)| {
            *cover = blend::times((*cover).into(), old.get().into()) as u8;
        });
    }
    super::object(super::byte_array(thread, &mask.covers)?)
}

/// The font for what apps ask for: 1 for bold, 2 for slanted, 4 for mono and 8 for medium.
pub fn font(number: i32) -> Font {
    match number {
        4 | 6 | 12 | 14 => Font::Mono,
        5 | 7 => Font::MonoBold,
        8 | 10 => Font::Medium,
        2 => Font::Slanted,
        3 => Font::BoldSlanted,
        1 => Font::Bold,
        _ => Font::Regular,
    }
}

/// Writes one line. The place is where the letters stand.
fn write(_: &Thread, args: Args) -> Outcome {
    let target = Target::new(args.object(0), args.object(1), args.object(2));
    let units = text::units(args.object(3));
    let units = units[args.int(4) as usize..args.int(5) as usize].iter();
    let letters = char::decode_utf16(units.map(|unit| unit.get()));
    let line: String = letters.map(|letter| letter.unwrap_or('\u{FFFD}')).collect();
    let (x, y) = (args.float(6), args.float(7));
    let matrix = Matrix::new(args.object(10));
    let source = Source::new(args.object(11), args.object(12), args.object(13));
    let turns = Some(args.flag(14));
    let scale = matrix.scale();
    let size = outline::round(args.float(9) * scale);
    let style = Style::new(font(args.int(8)), size);
    let (place_x, place_y) = matrix.apply(x, y);
    let is_straight = matrix.is_straight();
    if is_straight && let (true, Source::Color(color)) = (target.is_simple(), &source) {
        let (color, alpha) = blend::split(*color);
        let (x, y) = (
            outline::round(place_x),
            outline::round(place_y) - style.ascent(),
        );
        target.with_canvas(|canvas| canvas.write_toward(x, y, style, &line, color, alpha, turns));
        return nothing();
    }
    // Letters can reach out of their line a bit.
    let border = size / 2 + 2 + target.soft * 2;
    let (width, height) = (uno::text::width(style, &line), style.line_height());
    if width <= 0 {
        return nothing();
    }
    let draw = |canvas: &mut Canvas, x, y| {
        canvas.write_toward(x, y, style, &line, 0xFF_FFFF, 256, turns);
    };
    if is_straight {
        let top = outline::round(place_y) - style.ascent();
        let all = Area::new(outline::round(place_x), top, width, height);
        let area = all.inside(-border);
        let area = area.overlap(&target.clip.inside(-target.soft * 2));
        if !area.is_empty() {
            let mask = Mask::drawn(area, |canvas| draw(canvas, all.x - area.x, all.y - area.y));
            target.paint(mask, &source);
        }
        return nothing();
    }
    let area = Area::new(0, 0, width + 2 * border, height + 2 * border);
    let flat = Mask::drawn(area, |canvas| draw(canvas, border, border));
    let start = (border as f32, (border + style.ascent()) as f32);
    let turned = outline::turned(&flat, &matrix.for_text(x, y, scale, start), &target.clip);
    if let Some(mask) = turned {
        target.paint(mask, &source);
    }
    nothing()
}

/// A soft shadow around a rounded area, which something will cover.
fn shadow(_: &Thread, args: Args) -> Outcome {
    let target = Target::new(args.object(0), args.object(1), args.object(2));
    let (x, y) = (args.int(3), args.int(4));
    let area = Area::new(x, y, args.int(5) - x, args.int(6) - y);
    let (radius, blur, offset) = (args.int(7), args.int(8).max(1), args.int(9));
    let alpha = args.int(10) as u32;
    if area.is_empty() {
        return nothing();
    }
    if target.is_simple() {
        target.with_canvas(|canvas| canvas.shadow(area, radius, blur, offset, 0, alpha));
        return nothing();
    }
    let around = area.inside(-blur).moved(0, offset).overlap(&target.clip);
    if !around.is_empty() {
        let mask = Mask::drawn(around, |canvas| {
            let area = area.moved(-around.x, -around.y);
            canvas.fill(canvas.area(), 0xFF_FFFF);
            canvas.shadow(area, radius, blur, offset, 0, alpha);
        });
        let covers = mask.covers.iter().map(|&cover| 255 - cover).collect();
        let area = mask.area;
        target.paint(Mask { area, covers }, &Source::Color(0xFF << 24));
    }
    nothing()
}

/// Makes a picture half as large, so that it can get small without losing much.
fn halve(_: &Thread, args: Args) -> Outcome {
    let (from, width, height) = (args.object(0), args.int(1) as usize, args.int(2) as usize);
    let (from, to) = (from.items::<u32>(), args.object(3).items::<u32>());
    let (new_width, new_height) = ((width / 2).max(1), (height / 2).max(1));
    for y in 0..new_height {
        for x in 0..new_width {
            let get = |dx: usize, dy: usize| {
                let (x, y) = ((2 * x + dx).min(width - 1), (2 * y + dy).min(height - 1));
                from[y * width + x].get()
            };
            let all = [get(0, 0), get(1, 0), get(0, 1), get(1, 1)];
            let part = |shift: u32| {
                let sum: u32 = all.iter().map(|pixel| pixel >> shift & 0xFF).sum();
                ((sum + 2) / 4) << shift
            };
            to[y * new_width + x].set(part(0) | part(8) | part(16) | part(24));
        }
    }
    nothing()
}

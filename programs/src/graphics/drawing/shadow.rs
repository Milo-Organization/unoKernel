//! Soft shadows.

use super::round::{Corners, Rounded};
use super::{Area, Canvas};

/// How dark a blurred edge is, from as far inside as the blur reaches to as far
/// outside, in 1/4096. This follows a bell curve with half the blur as its
/// deviation.
const FALL: [i64; 33] = [
    4096, 4063, 4022, 3970, 3907, 3831, 3740, 3634, 3513, 3375, 3221, 3052, 2870, 2675, 2472, 2261,
    2048, 1835, 1624, 1421, 1226, 1044, 875, 721, 583, 462, 356, 265, 189, 126, 74, 33, 0,
];

/// Small steps that are added in a pattern, so that a wide soft shadow has no
/// visible bands.
const DITHER: [[u64; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// The strength at a distance from the edge, both in 1/256 pixels.
fn strength(distance: i64, blur: i64) -> i64 {
    // 32 steps from one end to the other, each with 256 parts.
    let place = ((distance + blur) * (16 * 256) / blur).clamp(0, 32 * 256);
    let (step, rest) = ((place / 256) as usize, place % 256);
    let from = FALL[step];
    let to = FALL[(step + 1).min(32)];
    from + (to - from) * rest / 256
}

/// Puts the three colors of a pixel far enough apart to multiply them at once.
fn spread(pixel: u32) -> u64 {
    let pixel = u64::from(pixel);
    (pixel & 0xFF) | (pixel & 0xFF00) << 12 | (pixel & 0x00FF_0000) << 24
}

impl Canvas<'_> {
    /// A soft shadow of a rounded area, moved down by `offset_y`. Nothing gets
    /// drawn where the area covers all of a pixel. `blur` is how far it reaches, and `alpha`
    /// (0..=256) how dark it is in the middle.
    pub fn shadow(
        &mut self,
        area: Area,
        radius: i32,
        blur: i32,
        offset_y: i32,
        color: u32,
        alpha: u32,
    ) {
        let alpha = i64::from(alpha.min(256));
        if alpha == 0 || area.is_empty() {
            return;
        }
        let blur = blur.clamp(0, 512);
        let offset_y = offset_y.clamp(-4096, 4096);
        let moved = area.moved(0, offset_y);
        let reach = Area::new(
            moved.x.saturating_sub(blur),
            moved.y.saturating_sub(blur),
            moved.width.saturating_add(2 * blur),
            moved.height.saturating_add(2 * blur),
        );
        let visible = self.visible(&reach);
        if visible.is_empty() {
            return;
        }
        let hole = Rounded::new(&area, Corners::from(radius));

        // The moved area, as its middle and half its size.
        let half_width = i64::from(moved.width) * 128;
        let half_height = i64::from(moved.height) * 128;
        let center_x = i64::from(moved.x) * 256 + half_width;
        let center_y = i64::from(moved.y) * 256 + half_height;
        // A blurred corner is rounder than a sharp one.
        // The limit keeps the squares below small enough.
        let round = (i64::from(radius.max(blur).clamp(0, 1 << 20)) * 256)
            .min(half_width)
            .min(half_height);
        let soft = (i64::from(blur) * 256).max(128);
        let color = spread(color);

        for y in visible.y..visible.bottom() {
            let down = (i64::from(y) * 256 + 128 - center_y).abs() - (half_height - round);
            let number = i64::from(y) - hole.y;
            let under = (number >= 0 && number < hole.height).then(|| hole.row(number));
            let (skip_from, skip_to) = match &under {
                Some(edges) => (hole.x + edges.0.full, hole.x + hole.width - edges.1.full),
                None => (i64::MAX, i64::MAX),
            };
            let (left, right) = (i64::from(visible.x), i64::from(visible.right()));
            let skip_from = skip_from.clamp(left, right);
            let skip_to = skip_to.clamp(skip_from, right);
            let pattern = &DITHER[(y & 3) as usize];
            let row = self.row(y, visible.x..visible.right());

            for (from, to) in [(left, skip_from), (skip_to, right)] {
                let pixels = &mut row[(from - left) as usize..(to - left) as usize];
                for (column, pixel) in (from..).zip(pixels) {
                    let along = (column * 256 + 128 - center_x).abs() - (half_width - round);
                    let distance = if along > 0 && down > 0 {
                        (along * along + down * down).isqrt() - round
                    } else {
                        along.max(down) - round
                    };
                    if distance >= soft {
                        continue;
                    }
                    // Pixels at the edge of a corner get all of it. What
                    // is drawn there afterwards covers its share of it, and
                    // anything less would leave a light seam.
                    let amount = ((strength(distance, soft) * alpha) >> 8) as u64;
                    let step = pattern[(column & 3) as usize] * 256 + 128;
                    let mixed = spread(*pixel) * (4096 - amount)
                        + color * amount
                        + step * (1 | 1 << 20 | 1 << 40);
                    *pixel = ((mixed >> 12 & 0xFF)
                        | (mixed >> 32 & 0xFF) << 8
                        | (mixed >> 52 & 0xFF) << 16) as u32;
                }
            }
        }
    }
}

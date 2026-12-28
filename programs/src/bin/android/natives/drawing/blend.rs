//! Mixes two colors, in all the ways that Android knows.

pub const CLEAR: u8 = 0;
/// What everything does that does not say otherwise.
pub const OVER: u8 = 3;

/// Multiplies two parts of 255.
pub fn times(one: u32, two: u32) -> u32 {
    let product = one * two + 128;
    (product + (product >> 8)) >> 8
}

/// Multiplies all four parts of a color with a part of 255.
pub fn scale(color: u32, amount: u32) -> u32 {
    if amount >= 255 {
        return color;
    }
    let two = |both: u32| {
        let product = both * amount + 0x0080_0080;
        (product + (product >> 8 & 0x00FF_00FF)) >> 8 & 0x00FF_00FF
    };
    two(color & 0x00FF_00FF) | two(color >> 8 & 0x00FF_00FF) << 8
}

/// From a color as people write it to one that is multiplied with its alpha.
pub fn multiplied(color: u32) -> u32 {
    let alpha = color >> 24;
    scale(color | 0xFF << 24, alpha)
}

/// The other way around.
pub fn divided(color: u32) -> u32 {
    let alpha = color >> 24;
    if alpha == 0 || alpha == 255 {
        return color;
    }
    let part = |shift: u32| (((color >> shift & 0xFF) * 255 + alpha / 2) / alpha).min(255) << shift;
    alpha << 24 | part(16) | part(8) | part(0)
}

/// The color without alpha, and the alpha from 0 to 256.
pub fn split(color: u32) -> (u32, u32) {
    let alpha = color >> 24;
    (divided(color) & 0xFF_FFFF, alpha + (alpha >> 7))
}

/// Puts a color on another one, where only a part of the pixel gets covered.
pub fn mix(mode: u8, new: u32, old: u32, cover: u32) -> u32 {
    if mode == OVER {
        let new = scale(new, cover);
        return match new >> 24 {
            255 => new,
            0 => old,
            alpha => new + scale(old, 255 - alpha),
        };
    }
    let mixed = blend(mode, new, old);
    if cover >= 255 {
        return mixed;
    }
    scale(mixed, cover) + scale(old, 255 - cover)
}

/// Mixes two colors that are multiplied with their alphas.
pub fn blend(mode: u8, new: u32, old: u32) -> u32 {
    let (a, b) = (new >> 24, old >> 24);
    // How much of both stays, for the modes that work like this.
    let shares = match mode {
        CLEAR => Some((0, 0)),
        1 => Some((255, 0)),
        2 => Some((0, 255)),
        OVER => Some((255, 255 - a)),
        4 => Some((255 - b, 255)),
        5 => Some((b, 0)),
        6 => Some((0, a)),
        7 => Some((255 - b, 0)),
        8 => Some((0, 255 - a)),
        9 => Some((b, 255 - a)),
        10 => Some((255 - b, a)),
        11 => Some((255 - b, 255 - a)),
        _ => None,
    };
    if let Some((one, two)) = shares {
        return scale(new, one) + scale(old, two);
    }
    let (alpha, wide_a, wide_b) = (a + b - times(a, b), a as i32, b as i32);
    let part = |shift: u32| {
        let (s, d) = ((new >> shift & 0xFF) as i32, (old >> shift & 0xFF) as i32);
        let product = |one: i32, two: i32| times(one.max(0) as u32, two.max(0) as u32) as i32;
        // What there is where only one of both is.
        let alone = product(s, 255 - wide_b) + product(d, 255 - wide_a);
        let hard = |s: i32, d: i32, wide_a: i32, wide_b: i32| {
            if 2 * s <= wide_a {
                2 * product(s, d)
            } else {
                product(wide_a, wide_b) - 2 * product(wide_a - s, wide_b - d)
            }
        };
        let result = match mode {
            12 => s + d,
            13 => product(s, d),
            14 => s + d - product(s, d),
            15 => alone + hard(d, s, wide_b, wide_a),
            16 => s + d - product(s, wide_b).max(product(d, wide_a)),
            17 => s + d - product(s, wide_b).min(product(d, wide_a)),
            18 if d == 0 => alone,
            18 if s >= wide_a => alone + product(wide_a, wide_b),
            18 => alone + product(wide_a, wide_b).min(product(d, wide_a) * wide_a / (wide_a - s)),
            19 if d >= wide_b => alone + product(wide_a, wide_b),
            19 if s == 0 => alone,
            19 => {
                let both = product(wide_a, wide_b);
                alone + both - both.min(product(wide_b - d, wide_a) * wide_a / s)
            }
            20 | 21 => alone + hard(s, d, wide_a, wide_b),
            22 => s + d - 2 * product(s, wide_b).min(product(d, wide_a)),
            23 => s + d - 2 * product(s, d),
            _ => alone + product(s, d),
        };
        (result.clamp(0, 255) as u32) << shift
    };
    let alpha = match mode {
        12 => (a + b).min(255),
        13 => times(a, b),
        _ => alpha,
    };
    alpha << 24 | part(16) | part(8) | part(0)
}

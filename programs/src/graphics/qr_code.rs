//! Square codes that phones can read with their camera, for links that are too long to
//! type.

use core::fmt::{self, Write};

/// The space around it that a camera needs to find it, in squares.
pub const BORDER: usize = 2;

/// How many bytes fit into each size, together with those that correct mistakes, how
/// many of those each part has, and how many parts there are.
const MOST: usize = 17 + 4 * SIZES.len();
const MOST_BYTES: usize = 292;
const MOST_CORRECTING: usize = 30;
const SIZES: [(usize, usize, usize); 9] = [
    (26, 7, 1),
    (44, 10, 1),
    (70, 15, 1),
    (100, 20, 1),
    (134, 26, 1),
    (172, 18, 2),
    (196, 20, 2),
    (242, 24, 2),
    (292, 30, 2),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrCode {
    size: usize,
    /// Which squares are dark, row by row.
    dark: [[bool; MOST]; MOST],
    /// Those that are the same whatever the code says.
    fixed: [[bool; MOST]; MOST],
}

impl QrCode {
    /// Makes a code for up to 230 bytes.
    pub fn new(data: &[u8]) -> Option<Self> {
        let fits = |&(all, correcting, parts): &(usize, usize, usize)| {
            data.len() + 2 <= all - correcting * parts
        };
        let version = SIZES.iter().position(fits)? + 1;
        let bytes = add_corrections(data, SIZES[version - 1]);
        let size = 17 + 4 * version;
        let mut empty = Self {
            size,
            dark: [[false; MOST]; MOST],
            fixed: [[false; MOST]; MOST],
        };
        empty.draw_fixed(version);
        empty.draw_bytes(&bytes);
        // The one with the fewest big spots of one color is the easiest to read.
        let all = (0..8).map(|pattern| empty.with_pattern(pattern));
        all.min_by_key(Self::count_problems)
    }

    /// How many squares there are in each row.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Is this square dark? Those around the code are light.
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        x < self.size && y < self.size && self.dark[y][x]
    }

    fn set(&mut self, x: usize, y: usize, is_dark: bool) {
        self.dark[y][x] = is_dark;
        self.fixed[y][x] = true;
    }

    fn draw_fixed(&mut self, version: usize) {
        let size = self.size;
        for i in 0..size {
            self.set(6, i, i % 2 == 0);
            self.set(i, 6, i % 2 == 0);
        }
        // The three corners that show how it is turned.
        for (left, top) in [(0, 0), (size - 7, 0), (0, size - 7)] {
            for y in top.saturating_sub(1)..(top + 8).min(size) {
                for x in left.saturating_sub(1)..(left + 8).min(size) {
                    let distance = x.abs_diff(left + 3).max(y.abs_diff(top + 3));
                    self.set(x, y, distance != 2 && distance != 4);
                }
            }
        }
        let last = size - 7;
        let places: &[usize] = match version {
            1 => &[],
            2..7 => &[6, last],
            _ => &[6, (6 + last) / 2, last],
        };
        for &y in places {
            for &x in places {
                let is_corner = (x == 6 && (y == 6 || y == last)) || (y == 6 && x == last);
                for i in (0..25).filter(|_| !is_corner) {
                    let (dx, dy) = (i % 5, i / 5);
                    let distance = usize::abs_diff(dx, 2).max(usize::abs_diff(dy, 2));
                    self.set(x + dx - 2, y + dy - 2, distance != 1);
                }
            }
        }
        self.draw_pattern_number(0);
        if version >= 7 {
            let bits = version << 12 | rest_of(version << 12, 0x1F25);
            for i in 0..18 {
                let is_dark = bits >> i & 1 != 0;
                let (a, b) = (size - 11 + i % 3, i / 3);
                self.set(a, b, is_dark);
                self.set(b, a, is_dark);
            }
        }
    }

    fn draw_pattern_number(&mut self, pattern: usize) {
        // 1 stands for the smallest amount of corrections.
        let number = 1 << 3 | pattern;
        let bits = (number << 10 | rest_of(number << 10, 0x537)) ^ 0x5412;
        let size = self.size;
        for i in 0..15 {
            let is_dark = bits >> i & 1 != 0;
            let (x, y) = match i {
                0..6 => (8, i),
                6 | 7 => (8, i + 1),
                8 => (7, 8),
                _ => (14 - i, 8),
            };
            self.set(x, y, is_dark);
            let (x, y) = match i {
                0..8 => (size - 1 - i, 8),
                _ => (8, size - 15 + i),
            };
            self.set(x, y, is_dark);
        }
        self.set(8, size - 8, true);
    }

    /// Goes up and down in columns that are two squares wide, from the right.
    fn draw_bytes(&mut self, bytes: &[u8]) {
        let size = self.size;
        let mut bits = bytes
            .iter()
            .flat_map(|byte| (0..8).rev().map(move |i| byte >> i & 1 != 0));
        for number in 0..size / 2 {
            // The column with the dots on the left side does not count.
            let right = size - 1 - 2 * number;
            let right = if right <= 6 { right - 1 } else { right };
            for i in 0..size {
                let y = if number % 2 == 0 { size - 1 - i } else { i };
                for x in [right, right - 1] {
                    if !self.fixed[y][x] {
                        self.dark[y][x] = bits.next().unwrap_or(false);
                    }
                }
            }
        }
    }

    fn with_pattern(&self, pattern: usize) -> Self {
        let mut code = self.clone();
        for y in 0..self.size {
            for x in 0..self.size {
                let changes = match pattern {
                    0 => (x + y) % 2,
                    1 => y % 2,
                    2 => x % 3,
                    3 => (x + y) % 3,
                    4 => (x / 3 + y / 2) % 2,
                    5 => x * y % 2 + x * y % 3,
                    6 => (x * y % 2 + x * y % 3) % 2,
                    _ => ((x + y) % 2 + x * y % 3) % 2,
                };
                code.dark[y][x] ^= changes == 0 && !self.fixed[y][x];
            }
        }
        code.draw_pattern_number(pattern);
        code
    }

    fn count_problems(&self) -> usize {
        let mut problems = 0;
        for a in 0..self.size {
            for is_row in [true, false] {
                let at = |b| {
                    if is_row {
                        self.is_dark(b, a)
                    } else {
                        self.is_dark(a, b)
                    }
                };
                let mut length = 1;
                for b in 1..=self.size {
                    if b < self.size && at(b) == at(b - 1) {
                        length += 1;
                        continue;
                    }
                    problems += if length >= 5 { length - 2 } else { 0 };
                    length = 1;
                }
            }
        }
        for y in 1..self.size {
            for x in 1..self.size {
                let color = self.is_dark(x, y);
                let others = [(x - 1, y), (x, y - 1), (x - 1, y - 1)];
                let is_spot = others.iter().all(|&(x, y)| self.is_dark(x, y) == color);
                problems += if is_spot { 3 } else { 0 };
            }
        }
        let dark = self.dark.as_flattened().iter();
        let dark = dark.filter(|&&is_dark| is_dark).count();
        problems + (dark * 20 / (self.size * self.size)).abs_diff(10) * 10
    }
}

/// Shows it with characters, two rows in one line. The light squares are the ones that
/// get drawn, because text is mostly light on dark.
impl fmt::Display for QrCode {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let end = self.size + 2 * BORDER;
        let is_light = |x: usize, y: usize| {
            // What is above and left of the code becomes very big, so it is not dark.
            y < end && !self.is_dark(x.wrapping_sub(BORDER), y.wrapping_sub(BORDER))
        };
        for y in (0..end).step_by(2) {
            for x in 0..end {
                f.write_char(match (is_light(x, y), is_light(x, y + 1)) {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (false, false) => ' ',
                })?;
            }
            f.write_char('\n')?;
        }
        Ok(())
    }
}

/// What is left of a number after dividing it, if adding never carries.
fn rest_of(mut number: usize, by: usize) -> usize {
    while number != 0 && number.ilog2() >= by.ilog2() {
        number ^= by << (number.ilog2() - by.ilog2());
    }
    number
}

/// Puts the length before the data, fills it up, and adds bytes that can correct
/// mistakes.
fn add_corrections(
    data: &[u8],
    (all, correcting, parts): (usize, usize, usize),
) -> [u8; MOST_BYTES] {
    let room = all - correcting * parts;
    let mut bytes = [0; MOST_BYTES];
    // 4 stands for bytes. It takes half a byte, so all others are shifted.
    (bytes[0], bytes[1]) = (0x40 | (data.len() >> 4) as u8, (data.len() << 4) as u8);
    for (i, byte) in data.iter().enumerate() {
        bytes[i + 1] |= byte >> 4;
        bytes[i + 2] = byte << 4;
    }
    let filling = [0xEC, 0x11].into_iter().cycle();
    for (byte, filling) in bytes[data.len() + 2..room].iter_mut().zip(filling) {
        *byte = filling;
    }

    // This has the highest number at the front, which is always one and left out.
    let mut divisor = [0; MOST_CORRECTING];
    divisor[correcting - 1] = 1;
    let mut root = 1;
    for _ in 0..correcting {
        for i in 0..correcting {
            let next = divisor[..correcting].get(i + 1).copied().unwrap_or(0);
            divisor[i] = multiply(divisor[i], root) ^ next;
        }
        root = multiply(root, 2);
    }
    // The parts take turns, so that a spot does not hit only one of them.
    let mut result = [0; MOST_BYTES];
    let length = room / parts;
    for (number, part) in bytes[..room].chunks(length).enumerate() {
        let mut rest = [0; MOST_CORRECTING];
        for (i, byte) in part.iter().enumerate() {
            result[i * parts + number] = *byte;
            let factor = byte ^ rest[0];
            rest.rotate_left(1);
            rest[MOST_CORRECTING - 1] = 0;
            for (rest, by) in rest.iter_mut().zip(&divisor[..correcting]) {
                *rest ^= multiply(*by, factor);
            }
        }
        for (i, byte) in rest[..correcting].iter().enumerate() {
            result[room + i * parts + number] = *byte;
        }
    }
    result
}

fn multiply(a: u8, b: u8) -> u8 {
    let mut result = 0u16;
    for i in (0..8).rev() {
        result = (result << 1) ^ ((result >> 7) * 0x11D);
        result ^= u16::from(b >> i & 1) * u16::from(a);
    }
    result as u8
}

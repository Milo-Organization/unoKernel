//! The characters that draw lines and blocks in terminals. They get worked out
//! for the size of a cell instead of coming from a font, so that they are sharp
//! and always meet the ones next to them.

use crate::graphics::drawing::{Area, Canvas};
use crate::graphics::outline::{self, Step};

/// Whether a character gets drawn here.
pub(super) fn has(character: char) -> bool {
    ('\u{2500}'..='\u{259F}').contains(&character)
}

/// For U+2500 to U+257F, the lines that go left, right, up and down from the
/// middle: 1 is thin, 2 is heavy, 3 is double. Five bytes for each character.
const ARMS: &[u8; 640] = b"\
1100 2200 0011 0022 0000 0000 0000 0000 0000 0000 0000 0000 0101 0201 0102 0202 \
1001 2001 1002 2002 0110 0210 0120 0220 1010 2010 1020 2020 0111 0211 0121 0112 \
0122 0221 0212 0222 1011 2011 1021 1012 1022 2021 2012 2022 1101 2101 1201 2201 \
1102 2102 1202 2202 1110 2110 1210 2210 1120 2120 1220 2220 1111 2111 1211 2211 \
1121 1112 1122 2121 1221 2112 1212 2221 2212 2122 1222 2222 0000 0000 0000 0000 \
3300 0033 0301 0103 0303 3001 1003 3003 0310 0130 0330 3010 1030 3030 0311 0133 \
0333 3011 1033 3033 3301 1103 3303 3310 1130 3330 3311 1133 3333 0000 0000 0000 \
0000 0000 0000 0000 1000 0010 0100 0001 2000 0020 0200 0002 1200 0012 2100 0021 ";

/// One direction of a line, seen along itself.
#[derive(Clone, Copy)]
struct Arm {
    weight: u8,
    /// The two arms across it: the one towards lower and higher coordinates.
    before: u8,
    after: u8,
    goes_back: bool,
}

/// Where the line starts (or ends, for one that goes back) along its way.
/// `side` says which of the two lines of a double one this is.
fn reach(arm: Arm, side: u8, middle: i32, thin: i32) -> i32 {
    let (same, other) = if side == 1 {
        (arm.after, arm.before)
    } else {
        (arm.before, arm.after)
    };
    // The lines of the arms across that this one can stop at.
    let near = if arm.goes_back {
        middle - thin
    } else {
        middle + thin
    };
    let far = if arm.goes_back {
        middle + thin
    } else {
        middle - thin
    };
    let single = |weight: u8| {
        let width = thickness(weight, thin);
        (middle - (width - thin) / 2, width)
    };
    let (start, width) = if arm.weight == 3 {
        if same == 3 {
            (near, thin)
        } else if other == 3 {
            (far, thin)
        } else {
            single(same.max(other).max(1))
        }
    } else if arm.before == 3 && arm.after == 3 {
        (near, thin)
    } else if arm.before == 3 || arm.after == 3 {
        (far, thin)
    } else {
        let across = arm.before.max(arm.after);
        single(if across == 0 { arm.weight } else { across })
    };
    if arm.goes_back { start + width } else { start }
}

fn thickness(weight: u8, thin: i32) -> i32 {
    if weight == 2 { 2 * thin } else { thin }
}

impl Canvas<'_> {
    pub(super) fn line_character(
        &mut self,
        cell: Area,
        size: i32,
        character: char,
        color: u32,
        alpha: u32,
    ) {
        let alpha = alpha.min(256);
        let code = u32::from(character);
        if code >= 0x2580 {
            return self.block(cell, code - 0x2580, color, alpha);
        }
        let thin = ((size + 4) / 12).max(1);
        match code {
            0x2504..=0x250B => {
                let kind = code - 0x2504;
                let pieces = if kind < 4 { 3 } else { 4 };
                self.dashes(
                    cell,
                    pieces,
                    kind % 4 >= 2,
                    thickness(1 + (kind % 2) as u8, thin),
                    color,
                    alpha,
                );
            }
            0x254C..=0x254F => {
                let kind = code - 0x254C;
                self.dashes(
                    cell,
                    2,
                    kind >= 2,
                    thickness(1 + (kind % 2) as u8, thin),
                    color,
                    alpha,
                );
            }
            0x256D..=0x2570 => {
                // Which way the curve leaves: to the right and down, and so on.
                let (across, down) = [(1, 1), (-1, 1), (-1, -1), (1, -1)][(code - 0x256D) as usize];
                self.arc(cell, thin, (across, down), color, alpha);
            }
            0x2571..=0x2573 => {
                if code != 0x2572 {
                    self.diagonal(cell, thin, true, color, alpha);
                }
                if code != 0x2571 {
                    self.diagonal(cell, thin, false, color, alpha);
                }
            }
            _ => self.arms(cell, thin, (code - 0x2500) as usize, color, alpha),
        }
    }

    fn arms(&mut self, cell: Area, thin: i32, index: usize, color: u32, alpha: u32) {
        let Some(&[left, right, up, down]) = ARMS.get(5 * index..5 * index + 4) else {
            return;
        };
        let [left, right, up, down] = [left, right, up, down].map(|weight| weight - b'0');
        // The left top corner of a thin line through the middle.
        let middle_x = (cell.width - thin) / 2;
        let middle_y = (cell.height - thin) / 2;
        let ways = [
            (left, up, down, true, false),
            (right, up, down, false, false),
            (up, left, right, true, true),
            (down, left, right, false, true),
        ];
        for (weight, before, after, goes_back, is_upright) in ways {
            if weight == 0 {
                continue;
            }
            let arm = Arm {
                weight,
                before,
                after,
                goes_back,
            };
            let (along, across, length) = if is_upright {
                (middle_y, middle_x, cell.height)
            } else {
                (middle_x, middle_y, cell.width)
            };
            let width = thickness(weight, thin);
            let lines: &[(u8, i32)] = if weight == 3 {
                &[(0, -thin), (1, thin)]
            } else {
                &[(0, 0)]
            };
            for &(side, shift) in lines {
                let end = reach(arm, side, along, thin);
                let (from, to) = if goes_back { (0, end) } else { (end, length) };
                let side_at = across + shift - if weight == 2 { (width - thin) / 2 } else { 0 };
                let (line_width, side_width) = (to - from, if weight == 3 { thin } else { width });
                let area = if is_upright {
                    Area::new(cell.x + side_at, cell.y + from, side_width, line_width)
                } else {
                    Area::new(cell.x + from, cell.y + side_at, line_width, side_width)
                };
                self.shade(area.overlap(&cell), color, alpha);
            }
        }
    }

    fn dashes(
        &mut self,
        cell: Area,
        pieces: i32,
        is_upright: bool,
        width: i32,
        color: u32,
        alpha: u32,
    ) {
        let length = if is_upright { cell.height } else { cell.width };
        for piece in 0..pieces {
            let from = piece * length / pieces;
            let space = (length / pieces / 3).max(1);
            let dash = ((piece + 1) * length / pieces - from - space).max(1);
            let area = if is_upright {
                Area::new(
                    cell.x + (cell.width - width) / 2,
                    cell.y + from,
                    width,
                    dash,
                )
            } else {
                Area::new(
                    cell.x + from,
                    cell.y + (cell.height - width) / 2,
                    dash,
                    width,
                )
            };
            self.shade(area.overlap(&cell), color, alpha);
        }
    }

    /// A round corner from the middle of one side to the middle of another.
    fn arc(&mut self, cell: Area, thin: i32, (across, down): (i32, i32), color: u32, alpha: u32) {
        let half = thin * 32;
        // The middle of the lines, at the same pixels as the straight ones.
        let x = (cell.x + (cell.width - thin) / 2) * 64 + half;
        let y = (cell.y + (cell.height - thin) / 2) * 64 + half;
        let edge_x = if across > 0 { cell.right() } else { cell.x } * 64;
        let edge_y = if down > 0 { cell.bottom() } else { cell.y } * 64;
        let radius = (cell.width * 32).min(cell.height * 32);
        let (half_x, half_y) = (across * half, down * half);
        let (radius_x, radius_y) = (across * radius, down * radius);
        let steps = [
            Step::Move(x - half_x, edge_y),
            Step::Line(x - half_x, y + radius_y),
            Step::Curve(x - half_x, y - half_y, x + radius_x, y - half_y),
            Step::Line(edge_x, y - half_y),
            Step::Line(edge_x, y + half_y),
            Step::Line(x + radius_x, y + half_y),
            Step::Curve(x + half_x, y + half_y, x + half_x, y + radius_y),
            Step::Line(x + half_x, edge_y),
        ];
        outline::fill_within(self, cell, steps.into_iter(), color, alpha, None);
    }

    fn diagonal(&mut self, cell: Area, thin: i32, goes_up: bool, color: u32, alpha: u32) {
        let half = thin * 40;
        let (left, right) = (cell.x * 64, cell.right() * 64);
        let (from, to) = if goes_up {
            (cell.bottom() * 64, cell.y * 64)
        } else {
            (cell.y * 64, cell.bottom() * 64)
        };
        let steps = [
            Step::Move(left - half, from),
            Step::Line(left + half, from),
            Step::Line(right + half, to),
            Step::Line(right - half, to),
        ];
        outline::fill_within(self, cell, steps.into_iter(), color, alpha, None);
    }

    /// U+2580 to U+259F.
    fn block(&mut self, cell: Area, number: u32, color: u32, alpha: u32) {
        let Area {
            x,
            y,
            width,
            height,
        } = cell;
        // A number of eighths of the cell, rounded.
        let tall = |eighths: i32| (height * eighths + 4) / 8;
        let wide = |eighths: i32| (width * eighths + 4) / 8;
        let lower = |eighths| Area::new(x, y + height - tall(eighths), width, tall(eighths));
        let area = match number {
            0x00 => Area::new(x, y, width, tall(4)),
            0x01..=0x08 => lower(number as i32),
            0x09..=0x0F => Area::new(x, y, wide(16 - number as i32), height),
            0x10 => Area::new(x + wide(4), y, width - wide(4), height),
            0x11..=0x13 => return self.shade(cell, color, alpha * (number - 0x10) / 4),
            0x14 => Area::new(x, y, width, tall(1).max(1)),
            0x15 => Area::new(x + width - wide(1).max(1), y, wide(1).max(1), height),
            _ => {
                // Quarters: 1 top left, 2 top right, 4 bottom left, 8 bottom right.
                const QUARTERS: [u8; 10] = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14];
                let quarters = QUARTERS.get(number as usize - 0x16).copied().unwrap_or(0);
                for quarter in 0..4 {
                    if quarters & 1 << quarter == 0 {
                        continue;
                    }
                    let (is_right, is_low) = (quarter % 2 == 1, quarter >= 2);
                    let area = Area::new(
                        x + if is_right { wide(4) } else { 0 },
                        y + if is_low { tall(4) } else { 0 },
                        if is_right { width - wide(4) } else { wide(4) },
                        if is_low { height - tall(4) } else { tall(4) },
                    );
                    self.shade(area, color, alpha);
                }
                return;
            }
        };
        self.shade(area, color, alpha);
    }
}

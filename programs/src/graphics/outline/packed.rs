//! Reads the outlines of glyphs and icons.

use super::Step;

/// An outline as `tools/make-fonts.py` stores it, turned into steps. Every point
/// is a byte of flags and how far it is from the one before. Between two control
/// points there is a point on the outline that is left out.
#[derive(Clone)]
pub(crate) struct Packed<'a> {
    data: &'a [u8],
    /// The last point, in the units of the file.
    point: (i32, i32),
    /// From units of the file to 1/64 pixels, with 16 more bits.
    factor: i64,
    /// Where the zero of the file goes, in 1/64 pixels.
    origin: (i32, i32),
    /// -1 if y goes up in the file, as it does in fonts.
    y_sign: i32,
    /// Where the ring that is being read began.
    start: Option<(i32, i32)>,
    control: Option<(i32, i32)>,
    /// The second step, when a point stands for two of them.
    pending: Option<Step>,
}

impl<'a> Packed<'a> {
    /// `pixels` of the screen stand for `units` of the file.
    pub(crate) fn new(
        data: &'a [u8],
        pixels: i32,
        units: i32,
        origin: (i32, i32),
        y_up: bool,
    ) -> Self {
        Self {
            data,
            point: (0, 0),
            factor: (i64::from(pixels) << 22) / i64::from(units.max(1)),
            origin,
            y_sign: if y_up { -1 } else { 1 },
            start: None,
            control: None,
            pending: None,
        }
    }

    fn byte(&mut self) -> Option<u8> {
        let (&first, rest) = self.data.split_first()?;
        self.data = rest;
        Some(first)
    }

    /// How far a point is from the last one, in one of the two directions.
    fn delta(&mut self, kind: u8) -> Option<i32> {
        match kind & 3 {
            0 => Some(0),
            1 => Some(i32::from(self.byte()? as i8)),
            _ => Some(i32::from(i16::from_le_bytes([self.byte()?, self.byte()?]))),
        }
    }

    fn place(&self) -> (i32, i32) {
        let scaled = |value: i32| ((i64::from(value) * self.factor + 0x8000) >> 16) as i32;
        (
            self.origin.0.saturating_add(scaled(self.point.0)),
            self.origin
                .1
                .saturating_add(self.y_sign * scaled(self.point.1)),
        )
    }
}

impl Iterator for Packed<'_> {
    type Item = Step;

    fn next(&mut self) -> Option<Step> {
        if let Some(step) = self.pending.take() {
            return Some(step);
        }
        loop {
            let flags = self.byte()?;
            let x = self.delta(flags >> 2)?;
            let y = self.delta(flags >> 4)?;
            self.point = (self.point.0.wrapping_add(x), self.point.1.wrapping_add(y));
            let (x, y) = self.place();
            let is_last = flags & 2 != 0;
            let Some(start) = self.start else {
                self.start = (!is_last).then_some((x, y));
                return Some(Step::Move(x, y));
            };
            let step = if flags & 1 != 0 {
                Some(match self.control.take() {
                    Some((a, b)) => Step::Curve(a, b, x, y),
                    None => Step::Line(x, y),
                })
            } else {
                self.control.replace((x, y)).map(|(a, b)| {
                    let half = |one: i32, two: i32| ((i64::from(one) + i64::from(two)) >> 1) as i32;
                    Step::Curve(a, b, half(a, x), half(b, y))
                })
            };
            if is_last {
                self.start = None;
                // `fill` closes rings with a straight line by itself.
                if let Some((a, b)) = self.control.take() {
                    let close = Step::Curve(a, b, start.0, start.1);
                    match step {
                        Some(_) => self.pending = Some(close),
                        None => return Some(close),
                    }
                }
            }
            if step.is_some() {
                return step;
            }
        }
    }
}

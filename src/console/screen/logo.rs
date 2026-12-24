//! The logo: a large one while the kernel starts, and a small one that scrolls
//! away with the text.

use super::{BACKGROUND, Canvas, LINE_HEIGHT, MARGIN};
use crate::util::png::{MAX_WIDTH, Picture, Pixel, Workspace};
use crate::util::sync::{BootCell, SpinLock};

/// How many rows of text the small logo takes the place of. The last one stays
/// empty.
pub const ROWS: usize = 7;

/// The largest that the small logo gets, in pixels.
const MAX_SMALL: (usize, usize) = (640, 240);

/// The small logo, as it is on the screen.
pub struct Logo {
    width: usize,
    height: usize,
    /// One row after another, without gaps.
    pixels: [u32; MAX_SMALL.0 * MAX_SMALL.1],
}

static LOGO: BootCell<Logo> = BootCell::new(Logo {
    width: 0,
    height: 0,
    pixels: [0; MAX_SMALL.0 * MAX_SMALL.1],
});

struct Memory {
    workspace: Workspace,
    large: Sums,
    small: Sums,
}

static MEMORY: SpinLock<Memory> = SpinLock::new(Memory {
    workspace: Workspace::new(),
    large: Sums::new(),
    small: Sums::new(),
});

/// Draws the large logo. Returns the small one, and where the large one ends.
/// If this fails, some of the logo can be on the screen.
pub fn draw(canvas: &Canvas, picture: &[u8]) -> Result<(&'static Logo, usize), &'static str> {
    let picture = Picture::new(picture)?;
    let size = (picture.width, picture.height);
    let screen = canvas.framebuffer;
    let (width, height) = fit(size, (screen.width * 9 / 20, screen.height * 7 / 20));
    let left = (screen.width - width) / 2;
    // A bit above the middle, because the bar goes below.
    let top = (screen.height - height) * 9 / 20;

    let row = LINE_HEIGHT * canvas.scale;
    let line = screen.width.saturating_sub(2 * MARGIN * canvas.scale);
    let most = (MAX_SMALL.0.min(line), MAX_SMALL.1.min((ROWS - 1) * row));
    let small_size = fit(size, most);

    let mut memory = MEMORY.try_lock().ok_or("it is being drawn already")?;
    let Memory {
        workspace,
        large,
        small,
    } = &mut *memory;
    let mut large = Scaler::new(size, (width, height), large);
    let mut small = Scaler::new(size, small_size, small);
    {
        // SAFETY: the console only gets the logo after this, and nobody draws
        // a second one, because there is only one start.
        let logo = unsafe { LOGO.get_mut() };
        (logo.width, logo.height) = small_size;
        picture.read(workspace, |pixels| {
            large.add(pixels, |x, y, color| {
                let color = screen.format.pack(color);
                canvas.paint(left + x, top + y, color);
            });
            small.add(pixels, |x, y, color| {
                logo.pixels[y * small_size.0 + x] = screen.format.pack(color);
            });
        })?;
    }
    Ok((LOGO.get(), top + height))
}

impl Logo {
    /// Is there enough room for it, and for text below?
    pub fn fits(&self, canvas: &Canvas) -> bool {
        canvas.rows >= 3 * ROWS
    }

    /// Draws what is left after some rows have scrolled away, and removes the
    /// last row of what was there before.
    pub fn draw(&self, canvas: &Canvas, gone: usize) {
        let margin = MARGIN * canvas.scale;
        let row = LINE_HEIGHT * canvas.scale;
        let hidden = (gone * row).min(self.height);
        for (y, line) in self.pixels[..self.width * self.height]
            .chunks_exact(self.width)
            .skip(hidden)
            .enumerate()
        {
            for (x, &color) in line.iter().enumerate() {
                canvas.paint(margin + x, margin + y, color);
            }
        }
        if gone > 0 {
            let end = self.height - hidden;
            canvas.fill(margin, margin + end, self.width, row, canvas.background);
        }
    }

    /// The color at a place on the screen, if the logo covers it.
    pub fn pixel(&self, canvas: &Canvas, gone: usize, x: usize, y: usize) -> Option<u32> {
        let x = x.checked_sub(MARGIN * canvas.scale)?;
        let y = y.checked_sub(MARGIN * canvas.scale)? + gone * LINE_HEIGHT * canvas.scale;
        (x < self.width && y < self.height).then(|| self.pixels[y * self.width + x])
    }
}

/// The largest size with the same shape that is not above `most`. Pictures only
/// ever get smaller, because they would not look good otherwise.
fn fit((width, height): (usize, usize), most: (usize, usize)) -> (usize, usize) {
    let most = (most.0.clamp(1, width), most.1.clamp(1, height));
    if width * most.1 > height * most.0 {
        (most.0, (height * most.0 / width).max(1))
    } else {
        ((width * most.1 / height).max(1), most.1)
    }
}

/// Adds up pixels. The colors count as much as they are solid, which is also the
/// last part.
struct Sums {
    /// For the current row of the picture.
    line: [[u32; 4]; MAX_WIDTH],
    /// For the current row of the result.
    total: [[u64; 4]; MAX_WIDTH],
}

impl Sums {
    const fn new() -> Self {
        Self {
            line: [[0; 4]; MAX_WIDTH],
            total: [[0; 4]; MAX_WIDTH],
        }
    }
}

/// Makes a picture smaller, by mixing all pixels that end up in the same place.
struct Scaler<'a> {
    from: (usize, usize),
    to: (usize, usize),
    sums: &'a mut Sums,
    /// The row of the result, and how much is missing from it.
    row: usize,
    missing: usize,
}

impl<'a> Scaler<'a> {
    fn new(from: (usize, usize), to: (usize, usize), sums: &'a mut Sums) -> Self {
        sums.total[..to.0].fill([0; 4]);
        Self {
            from,
            to,
            sums,
            row: 0,
            missing: from.1,
        }
    }

    /// Takes the next row of the picture. Calls `emit` with the place and color
    /// of every pixel that is done.
    fn add(&mut self, pixels: &[Pixel], mut emit: impl FnMut(usize, usize, [u8; 3])) {
        // Each pixel of the picture is as wide as the result, and each one of
        // the result is as wide as the picture. That avoids fractions.
        let line = &mut self.sums.line[..self.to.0];
        line.fill([0; 4]);
        let (mut x, mut missing) = (0, self.from.0);
        for &[red, green, blue, alpha] in pixels {
            let alpha = u32::from(alpha);
            let values = [
                u32::from(red) * alpha,
                u32::from(green) * alpha,
                u32::from(blue) * alpha,
                alpha,
            ];
            spread(self.to.0, &mut x, &mut missing, self.from.0, |x, share| {
                for (sum, value) in line[x].iter_mut().zip(values) {
                    *sum += value * share as u32;
                }
            });
        }

        let (from, to) = (self.from, self.to);
        let Sums { line, total } = &mut *self.sums;
        let (line, total) = (&line[..to.0], &mut total[..to.0]);
        let mut done = self.row;
        spread(
            to.1,
            &mut self.row,
            &mut self.missing,
            from.1,
            |y, share| {
                if y != done {
                    finish_row(total, from, |x, color| emit(x, done, color));
                    done = y;
                }
                for (sums, values) in total.iter_mut().zip(line) {
                    for (sum, &value) in sums.iter_mut().zip(values) {
                        *sum += u64::from(value) * share as u64;
                    }
                }
            },
        );
        if self.row != done {
            finish_row(total, from, |x, color| emit(x, done, color));
        }
    }
}

/// Divides something among places that each have room for `room`, starting with
/// one that still has `missing` left.
fn spread(
    mut size: usize,
    place: &mut usize,
    missing: &mut usize,
    room: usize,
    mut add: impl FnMut(usize, usize),
) {
    while size > 0 {
        let share = size.min(*missing);
        add(*place, share);
        size -= share;
        *missing -= share;
        if *missing == 0 {
            *place += 1;
            *missing = room;
        }
    }
}

/// Puts a row on the background, and starts a new one.
fn finish_row(total: &mut [[u64; 4]], from: (usize, usize), mut emit: impl FnMut(usize, [u8; 3])) {
    let most = (from.0 * from.1 * 255) as u64;
    for (x, sums) in total.iter_mut().enumerate() {
        let [red, green, blue, alpha] = core::mem::take(sums);
        let clear = most - alpha;
        let mut color = [red, green, blue];
        for (part, background) in color.iter_mut().zip(BACKGROUND) {
            *part = (*part + u64::from(background) * clear + most / 2) / most;
        }
        emit(x, color.map(|part| part as u8));
    }
}

pub fn self_test() {
    crate::util::png::self_test(&mut MEMORY.lock().workspace);
    assert_eq!(fit((1000, 400), (500, 300)), (500, 200));
    assert_eq!(fit((1000, 400), (900, 100)), (250, 100));
    assert_eq!(fit((30, 20), (900, 900)), (30, 20));
    assert_eq!(fit((4000, 1), (100, 100)), (100, 1));

    // Three by three pixels become two by two.
    let (white, clear) = ([255; 4], [255, 255, 255, 0]);
    let rows = [
        [white, white, clear],
        [white, white, clear],
        [clear, clear, [255, 0, 0, 255]],
    ];
    let mut memory = MEMORY.lock();
    let mut scaler = Scaler::new((3, 3), (2, 2), &mut memory.small);
    let mut result = [[[0; 3]; 2]; 2];
    for row in rows {
        scaler.add(&row, |x, y, color| result[y][x] = color);
    }
    let mix = |color: [u8; 3], share: u32| {
        let mut mixed = [0; 3];
        for (i, part) in mixed.iter_mut().enumerate() {
            let sum = u32::from(color[i]) * share + u32::from(BACKGROUND[i]) * (9 - share);
            *part = ((sum * 2 + 9) / 18) as u8;
        }
        mixed
    };
    assert_eq!(result[0], [[255; 3], mix([255; 3], 3)]);
    assert_eq!(result[1][0], mix([255; 3], 3));
    // One part is white, four are red, and the other four are empty.
    let [red, green, blue] = result[1][1];
    let empty = |i: usize| u32::from(BACKGROUND[i]) * 4;
    assert_eq!(u32::from(red), (255 * 5 + empty(0) + 4) / 9);
    assert_eq!(u32::from(green), (255 + empty(1) + 4) / 9);
    assert_eq!(u32::from(blue), (255 + empty(2) + 4) / 9);
}

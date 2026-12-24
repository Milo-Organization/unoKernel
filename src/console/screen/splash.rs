//! The loading bar below the logo. Nobody knows how long starting takes, so
//! instead of filling up, a short piece slides from side to side.

use super::{BACKGROUND, Canvas};

/// How long it takes to get to the other side and back, in milliseconds.
const PERIOD: u64 = 2400;
/// What a screen pixel is divided into, for smooth edges and movement.
const PART: i32 = 256;
const LIGHT: [u8; 3] = [0xff; 3];
/// How much the empty bar stands out from the background, out of `PART`.
const TRACK_STRENGTH: i32 = 44;

pub struct Splash {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    /// Where the piece was drawn, in parts of a pixel from the left of the bar.
    shown: Option<i32>,
}

impl Splash {
    /// `above` is where the logo ends.
    pub fn new(canvas: &Canvas, above: usize) -> Self {
        let screen = canvas.framebuffer;
        let width = screen.width / 4;
        Self {
            left: (screen.width - width) / 2,
            top: above + (screen.height - above) / 5,
            width,
            height: (screen.height / 80).max(4),
            shown: None,
        }
    }

    /// The width of the piece that moves.
    fn piece(&self) -> i32 {
        self.width as i32 * PART * 3 / 10
    }

    /// Where the piece is at a time.
    fn place(&self, milliseconds: u64) -> i32 {
        const SIDE: i64 = PERIOD as i64 / 2;
        let time = (milliseconds % PERIOD) as i64;
        let time = SIDE - (time - SIDE).abs();
        // It slows down before it turns around.
        let room = i64::from(self.width as i32 * PART - self.piece());
        (room * time * time * (3 * SIDE - 2 * time) / SIDE.pow(3)) as i32
    }

    /// Only paints what changes.
    pub fn draw(&mut self, canvas: &Canvas, milliseconds: u64) {
        let place = self.place(milliseconds);
        let columns = match self.shown.replace(place) {
            Some(before) if before == place => return,
            Some(before) => {
                let first = before.min(place) / PART;
                let last = (before.max(place) + self.piece()) / PART + 1;
                first as usize..(last as usize).min(self.width)
            }
            None => 0..self.width,
        };
        for y in 0..self.height {
            for x in columns.clone() {
                let color = canvas.framebuffer.format.pack(self.color(x, y, place));
                canvas.paint(self.left + x, self.top + y, color);
            }
        }
    }

    fn color(&self, x: usize, y: usize, place: i32) -> [u8; 3] {
        let track = self.coverage(x, y, 0, self.width as i32 * PART);
        let piece = self.coverage(x, y, place, place + self.piece());
        let color = mix(BACKGROUND, LIGHT, track * TRACK_STRENGTH / PART);
        mix(color, LIGHT, piece)
    }

    /// How much of a pixel a shape with round ends covers, out of `PART`.
    fn coverage(&self, x: usize, y: usize, left: i32, right: i32) -> i32 {
        let radius = self.height as i32 * PART / 2;
        let middle = |pixel: usize| pixel as i32 * PART + PART / 2;
        let x = middle(x);
        let beside = (left + radius - x).max(x - (right - radius)).max(0);
        if beside > radius + PART {
            return 0;
        }
        let distance = (beside.pow(2) + (middle(y) - radius).pow(2)).isqrt();
        (radius - distance + PART / 2).clamp(0, PART)
    }
}

/// Mixes two colors. `share` is how much of the second one, out of `PART`.
fn mix(first: [u8; 3], second: [u8; 3], share: i32) -> [u8; 3] {
    let mut mixed = first;
    for (part, second) in mixed.iter_mut().zip(second) {
        let first = i32::from(*part);
        *part = (first + (i32::from(second) - first) * share / PART) as u8;
    }
    mixed
}

pub fn self_test() {
    let mut splash = Splash {
        left: 0,
        top: 0,
        width: 100,
        height: 10,
        shown: None,
    };
    let end = 70 * PART;
    assert_eq!(
        [0, PERIOD / 2, PERIOD].map(|t| splash.place(t)),
        [0, end, 0]
    );
    assert_eq!(splash.place(PERIOD / 4), end / 2);
    for time in 0..PERIOD / 2 {
        assert!(splash.place(time) <= splash.place(time + 1));
        assert_eq!(splash.place(time), splash.place(PERIOD - time));
    }
    // The corners are round, the piece is light, and the rest is see-through.
    let track = mix(BACKGROUND, LIGHT, TRACK_STRENGTH);
    assert_eq!(splash.color(0, 0, 0), BACKGROUND);
    assert_eq!(splash.color(99, 9, end), BACKGROUND);
    assert_eq!(splash.color(15, 5, 0), LIGHT);
    assert_eq!(splash.color(15, 0, 0), LIGHT);
    assert_eq!(splash.color(60, 5, 0), track);
    assert_eq!(splash.color(5, 5, end), track);
    assert_eq!(splash.color(30, 0, 0), track);

    // Moving it has to look the same as drawing all of it again.
    static mut PIXELS: [u32; 1000] = [0; 1000];
    let framebuffer = super::Framebuffer {
        base: (&raw mut PIXELS).cast(),
        width: 100,
        height: 10,
        stride: 100,
        format: super::PixelFormat::Rgb,
    };
    // SAFETY: only this test uses the memory, and it has the right size.
    let canvas = unsafe { Canvas::new(framebuffer) };
    for time in (0..PERIOD * 2).step_by(70) {
        splash.draw(&canvas, time);
        for i in 0..1000 {
            let color = splash.color(i % 100, i / 100, splash.place(time));
            // SAFETY: `i` is inside of the memory.
            let pixel = unsafe { framebuffer.base.add(i).read_volatile() };
            assert_eq!(pixel, framebuffer.format.pack(color), "{i} at {time} ms");
        }
    }
}

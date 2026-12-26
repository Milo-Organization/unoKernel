//! Checks what the screen shows.

use super::{Console, Framebuffer, LINE_HEIGHT, MARGIN, PanicScreen, PixelFormat, logo, splash};
use core::fmt;
use uno_shared::font;

/// Draws into ordinary memory and checks every pixel.
pub fn self_test(memory: &mut [u32; 1024]) {
    logo::self_test();
    splash::self_test();
    const UNTOUCHED: u32 = 0xdead_beef;
    let base = memory.as_mut_ptr();
    // Room for 3 characters by 2 lines, with 2 unused pixels after each row.
    let (width, height, stride) = (32, 28, 34);

    for (format, background, foreground) in [
        (PixelFormat::Rgb, 0x001c_1410, 0x00e6_ded8),
        (PixelFormat::Bgr, 0x0010_141c, 0x00d8_dee6),
    ] {
        let framebuffer = Framebuffer {
            base,
            width,
            height,
            stride,
            format,
        };
        let check = |lines: [&[u8; 3]; 2]| {
            for i in 0..memory.len() {
                let (x, y) = (i % stride, i / stride);
                let expected = if x >= width || y >= height {
                    UNTOUCHED
                } else if is_lit(lines, x, y) {
                    foreground
                } else {
                    background
                };
                // SAFETY: `i` is inside `memory`.
                let pixel = unsafe { base.add(i).read_volatile() };
                assert_eq!(pixel, expected, "{format:?} pixel at {x}, {y}");
            }
        };
        // SAFETY: `memory` is ours, and big enough for the framebuffer. The
        // console is out of use before the panic screen draws.
        unsafe {
            (0..memory.len()).for_each(|i| base.add(i).write_volatile(UNTOUCHED));
            // Wraps after "abc" and scrolls twice.
            let _ = fmt::Write::write_str(&mut Console::new(framebuffer), "abcd\nAI\n\u{e9}g");
            check([b"AI ", b"\xe9g "]);
            // Erases into the line before, and leaves no trace of the cursor.
            let mut console = Console::new(framebuffer);
            let _ = fmt::Write::write_str(&mut console, "abcde\u{8}\u{8}\u{8}");
            check([b"ab ", b"   "]);
            console.show_cursor(true);
            let cursor = base.add((MARGIN + font::SIZE) * stride + MARGIN + 2 * font::SIZE);
            assert_eq!(cursor.read_volatile(), foreground, "{format:?} cursor");
            let _ = fmt::Write::write_str(&mut console, "x");
            check([b"abx", b"   "]);
            console.show_cursor(true);
            console.clear();
            check([b"   ", b"   "]);
            let _ = fmt::Write::write_str(&mut console, "a");
            check([b"a  ", b"   "]);
            // The pointer leaves everything as it was, also at the edges.
            let mut places = (0..width).flat_map(|x| (0..height).map(move |y| (x, y)));
            assert!(places.all(|(x, y)| {
                console.show_pointer(x, y);
                base.add(y * stride + x).read_volatile() == 0
            }));
            let _ = fmt::Write::write_str(&mut console, "b");
            check([b"ab ", b"   "]);
            console.show_cursor(true);
            console.show_pointer(MARGIN + 2 * font::SIZE, MARGIN);
            console.show_pointer(0, 0);
            assert_eq!(cursor.read_volatile(), foreground, "{format:?} cursor");
            let _ = fmt::Write::write_str(&mut PanicScreen::new(framebuffer), "R2D2\nlost");
            check([b"R2D", b"2  "]);
        }
    }
}

/// Should this pixel of the test screen be part of a letter?
pub(super) fn is_lit(lines: [&[u8; 3]; 2], x: usize, y: usize) -> bool {
    let (Some(x), Some(y)) = (x.checked_sub(MARGIN), y.checked_sub(MARGIN)) else {
        return false;
    };
    let (column, row) = (x / font::SIZE, y / LINE_HEIGHT);
    if column >= 3 || row >= 2 || y % LINE_HEIGHT >= font::SIZE {
        return false;
    }
    let glyph = font::glyph(lines[row][column]);
    glyph[y % LINE_HEIGHT] & (0x80 >> (x % font::SIZE)) != 0
}

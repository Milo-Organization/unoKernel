//! Drawing on the screen, and everything that people do with keys and mouse.

use crate::abi::{self, Picture, Source};
pub use crate::abi::{KeyEvent, Mouse};
use crate::{Error, call};
use core::marker::PhantomData;

/// Draws a picture on the screen. Only the program that has the keyboard can do
/// this. Each pixel has blue in the lowest 8 bits, then green and red, as in
/// `0x00FF8000` for orange. There are `stride` of them from one row to the next.
///
/// Text covers the screen again when the program ends, or with `clear_screen`.
pub fn draw(
    pixels: &[u32],
    stride: usize,
    place: (u32, u32),
    size: (u32, u32),
) -> Result<(), Error> {
    let (width, height) = (size.0 as usize, size.1 as usize);
    let needed = match height.checked_sub(1) {
        Some(rows) if width > 0 => rows
            .checked_mul(stride)
            .and_then(|count| count.checked_add(width)),
        _ => Some(0),
    };
    if needed.is_none_or(|needed| needed > pixels.len()) {
        return Err(Error::BadArgument);
    }
    let picture = Picture {
        pixels: pixels.as_ptr() as u64,
        stride: u32::try_from(stride).map_err(|_| Error::BadArgument)?,
        width: size.0,
        height: size.1,
        x: place.0,
        y: place.1,
        reserved: 0,
    };
    // SAFETY: the kernel only reads the pixels, and all of them are there.
    unsafe { call(abi::DRAW, [&raw const picture as u64, 0, 0, 0]) }.map(|_| ())
}

/// Waits until any key is pressed or released, but not longer than a number of
/// milliseconds. After the first time, Control and C does not stop the program any
/// more. Control, Alt and Delete still does.
pub fn read_event_within(milliseconds: u64) -> Result<KeyEvent, Error> {
    // SAFETY: this takes no addresses.
    unsafe { call(abi::READ_EVENT, [milliseconds, 0, 0, 0]) }.map(KeyEvent::from_code)
}

/// Something to wait for, together with others.
#[repr(transparent)]
#[derive(Clone, Copy, Debug)]
pub struct Wait<'a> {
    source: Source,
    /// It has to stay open for that time.
    owner: PhantomData<&'a ()>,
}

impl Wait<'_> {
    pub(crate) fn new(kind: u64, value: u64) -> Self {
        Self {
            source: Source { kind, value },
            owner: PhantomData,
        }
    }

    /// This never happens.
    pub fn nothing() -> Self {
        Self::new(Source::NOTHING, 0)
    }

    /// Until there is a key for `read_key` or `read_event_within`.
    pub fn keys() -> Self {
        Self::new(Source::KEYS, 0)
    }

    /// Until the mouse is not in this state any more.
    pub fn mouse(known: Mouse) -> Self {
        Self::new(Source::MOUSE, known.to_code())
    }

    /// Waits until one of these happens, but not longer than a number of
    /// milliseconds. Returns the place of the first one that did.
    pub fn any(all: &[Self], timeout: u64) -> Result<usize, Error> {
        let arguments = [all.as_ptr() as u64, all.len() as u64, timeout, 0];
        // SAFETY: the kernel only reads them, and they are the same as a `Source`.
        unsafe { call(abi::WAIT_ANY, arguments) }.map(|place| place as usize)
    }
}

/// The width and height of the screen, in pixels.
pub fn screen_size() -> (u32, u32) {
    // SAFETY: this takes no addresses.
    let size = unsafe { call(abi::SCREEN_SIZE, [0; 4]) }.unwrap_or(0);
    ((size >> 16) as u32, (size & 0xFFFF) as u32)
}

//! Remembers what letters look like, as their pixels take much longer to work out than
//! to draw. This needs no heap: there is room for some hundred of them, and when that
//! runs out, it starts over.

use super::outline::{self, Contrast, Packed};
use super::{Area, Canvas, LIGHT_TEXT};
use crate::rows;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

/// The bytes for all letters. One of normal text needs about 150.
const ROOM: usize = 160 * 1024;
/// How many there can be, a power of two.
const PLACES: usize = 2048;
/// Larger ones are rare, and drawing them takes longer than finding out how they look.
const LARGEST: usize = 1600;

/// Everything that changes the pixels of a letter, besides its color.
pub(super) struct Looks<'a> {
    pub outline: &'static [u8],
    pub size: i32,
    pub units: i32,
    /// Where it starts between two pixels, in 1/64.
    pub place: i32,
    pub lean: i32,
    pub contrast: Option<&'a Contrast>,
}

impl Looks<'_> {
    /// Two numbers that no other looks have.
    fn key(&self) -> (usize, u64) {
        let contrast = match self.contrast {
            None => 0,
            Some(table) if core::ptr::eq(table, &LIGHT_TEXT) => 1,
            Some(_) => 2,
        };
        let parts = [self.size, self.units, self.place, self.lean, contrast];
        let bits = [10, 24, 6, 8, 2];
        let all = parts.iter().zip(bits).fold(0, |all, (&part, bits)| {
            all << bits | part as u32 as u64 & ((1 << bits) - 1)
        });
        (self.outline.as_ptr() as usize, all)
    }
}

#[derive(Clone, Copy)]
struct Entry {
    /// The outline is at zero for a place that is free.
    key: (usize, u64),
    start: u32,
    width: u16,
    height: u16,
}

struct Letters {
    entries: [Entry; PLACES],
    count: usize,
    masks: [u8; ROOM],
    used: usize,
}

struct Shared(UnsafeCell<Letters>);

// SAFETY: only the thread that has set `IS_BUSY` looks at it.
unsafe impl Sync for Shared {}

static IS_BUSY: AtomicBool = AtomicBool::new(false);
static LETTERS: Shared = Shared(UnsafeCell::new(Letters {
    entries: [Entry {
        key: (0, 0),
        start: 0,
        width: 0,
        height: 0,
    }; PLACES],
    count: 0,
    masks: [0; ROOM],
    used: 0,
}));

impl Letters {
    fn forget_all(&mut self) {
        self.entries.iter_mut().for_each(|entry| entry.key.0 = 0);
        self.masks[..self.used].fill(0);
        (self.count, self.used) = (0, 0);
    }

    /// The mask of a letter, which covers `bounds`.
    fn find(&mut self, bounds: Area, looks: &Looks) -> Option<&[u8]> {
        let size = bounds.width as usize * bounds.height as usize;
        if size > LARGEST {
            return None;
        }
        let key = looks.key();
        let mixed = (key.0 as u64 ^ key.1.rotate_left(29)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut place = (mixed >> 32) as usize % PLACES;
        while self.entries[place].key.0 != 0 {
            let entry = &self.entries[place];
            if entry.key == key {
                let is_same = (i32::from(entry.width), i32::from(entry.height))
                    == (bounds.width, bounds.height);
                let start = entry.start as usize;
                return is_same.then(|| &self.masks[start..start + size]);
            }
            place = (place + 1) % PLACES;
        }
        if self.used + size > ROOM || self.count >= PLACES / 2 {
            self.forget_all();
            place = (mixed >> 32) as usize % PLACES;
        }
        let mask = &mut self.masks[self.used..self.used + size];
        // As if it stood near the top left corner of the screen.
        let across = looks.place - bounds.x * 64;
        let down = -bounds.y * 64;
        let steps = Packed::new(looks.outline, looks.size, looks.units, (across, down), true);
        let steps = steps.map(move |step| step.leaned(down, looks.lean));
        let whole = Area::new(0, 0, bounds.width, bounds.height);
        if !outline::cover(mask, whole, steps, looks.contrast) {
            return None;
        }
        self.entries[place] = Entry {
            key,
            start: self.used as u32,
            width: bounds.width as u16,
            height: bounds.height as u16,
        };
        self.count += 1;
        self.used += size;
        Some(mask)
    }
}

impl Canvas<'_> {
    /// Draws a letter into `bounds` with the help of the masks. `origin` is where it
    /// starts, in whole pixels. Returns `false` if that is not possible now.
    pub(super) fn write_letter(
        &mut self,
        bounds: Area,
        origin: (i32, i32),
        looks: &Looks,
        color: u32,
        alpha: u32,
    ) -> bool {
        // Another thread that writes at the same time is rare, and not worth a wait.
        if IS_BUSY.swap(true, Ordering::Acquire) {
            return false;
        }
        // SAFETY: nobody else looks at it until this gives it back below.
        let letters = unsafe { &mut *LETTERS.0.get() };
        let around = bounds.moved(-origin.0, -origin.1);
        let mask = letters.find(around, looks);
        if let Some(mask) = mask {
            let visible = self.visible(&bounds);
            let first = (visible.x - bounds.x) as usize;
            for y in visible.y..visible.bottom() {
                let mask = &mask[(y - bounds.y) as usize * bounds.width as usize + first..];
                rows::mix_mask(self.row(y, visible.x..visible.right()), mask, color, alpha);
            }
        }
        IS_BUSY.store(false, Ordering::Release);
        mask.is_some()
    }
}

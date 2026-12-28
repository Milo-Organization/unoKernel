//! Objects of an app, as the code here handles them.
//!
//! An object starts with its class, in a short form of the address, and a word for
//! the heap. Its fields follow. Arrays have their length there, and their items
//! start at `ITEMS`.

use super::class::Class;
use core::cell::Cell;
use core::sync::atomic::{AtomicUsize, Ordering};

/// Addresses are kept as how many times eight bytes they are behind this.
static BASE: AtomicUsize = AtomicUsize::new(0);
/// How much memory can be reached like that.
const REACH: usize = 32 << 30;

const STATE: u32 = 4;
const LENGTH: u32 = 8;
/// Where the fields of an object start.
pub const FIELDS: u32 = 8;
/// Where the items of an array start.
pub const ITEMS: u32 = 16;

/// An object, or nothing. Registers and fields have only the number in here.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Object(pub u32);

pub const NULL: Object = Object(0);

/// The short form of an address, if it can have one. The first call decides which
/// ones can.
pub fn shorten(address: usize) -> Option<u32> {
    if BASE.load(Ordering::Relaxed) == 0 {
        BASE.store(address & !0xFFFF_FFFF, Ordering::Relaxed);
    }
    let distance = address.checked_sub(BASE.load(Ordering::Relaxed))?;
    (distance < REACH && distance > 0).then_some((distance / 8) as u32)
}

pub fn lengthen(short: u32) -> usize {
    BASE.load(Ordering::Relaxed) + short as usize * 8
}

/// Numbers that can be in fields and arrays. Any bits are a right value for them.
///
/// # Safety
/// That has to be true.
pub unsafe trait Plain: Copy + 'static {}

// SAFETY: they have no wrong values.
unsafe impl Plain for u8 {}
unsafe impl Plain for i8 {}
unsafe impl Plain for u16 {}
unsafe impl Plain for i16 {}
unsafe impl Plain for u32 {}
unsafe impl Plain for i32 {}
unsafe impl Plain for f32 {}
unsafe impl Plain for u64 {}
unsafe impl Plain for i64 {}
unsafe impl Plain for f64 {}
unsafe impl Plain for Object {}

impl Object {
    pub fn is_null(self) -> bool {
        self.0 == 0
    }

    pub fn some(self) -> Option<Self> {
        (!self.is_null()).then_some(self)
    }

    /// A field, or something else inside of the object.
    fn cell<T: Plain>(self, offset: u32) -> &'static Cell<T> {
        assert!(!self.is_null(), "an object is missing");
        // SAFETY: the heap keeps objects in place for as long as anyone has them.
        // Offsets come from the class, which knows how large its objects are.
        // Only one thread at a time runs code of the app.
        unsafe { &*((lengthen(self.0) + offset as usize) as *const Cell<T>) }
    }

    pub fn get<T: Plain>(self, offset: u32) -> T {
        self.cell(offset).get()
    }

    pub fn set<T: Plain>(self, offset: u32, value: T) {
        self.cell(offset).set(value);
    }

    pub fn class(self) -> &'static Class {
        // SAFETY: the heap puts the address of a class there, and classes stay.
        unsafe { &*(lengthen(self.get(0)) as *const Class) }
    }

    /// The word that only the heap uses.
    pub fn state(self) -> &'static Cell<u32> {
        self.cell(STATE)
    }

    /// How many items an array has.
    pub fn length(self) -> usize {
        self.get::<u32>(LENGTH) as usize
    }

    pub fn set_length(self, length: usize) {
        self.set(LENGTH, length as u32);
    }

    /// The items of an array. They must have the size that the array says.
    pub fn items<T: Plain>(self) -> &'static [Cell<T>] {
        let first: *const Cell<T> = self.cell(ITEMS);
        debug_assert!(self.class().item_size() == size_of::<T>());
        // SAFETY: as in `cell`, and there are that many of them.
        unsafe { core::slice::from_raw_parts(first, self.length()) }
    }

    /// Lets something use the items as a normal slice.
    pub fn with_items<T: Plain, R>(self, action: impl FnOnce(&mut [T]) -> R) -> R {
        let items = self.items::<T>();
        // SAFETY: `Cell` has the same form as what is in it. The callers do not run
        // code of the app in there, so nothing else uses the array.
        action(unsafe {
            core::slice::from_raw_parts_mut(items.as_ptr().cast_mut().cast(), items.len())
        })
    }

    /// Copies items to another array of the same kind, or to another place in this one.
    pub fn copy_items(self, start: usize, to: Self, place: usize, count: usize) {
        let size = self.class().item_size();
        assert!(size == to.class().item_size(), "the arrays are different");
        assert!(start + count <= self.length() && place + count <= to.length());
        let address = |array: Self, item: usize| lengthen(array.0) + ITEMS as usize + item * size;
        // SAFETY: both parts are in their arrays, and any bits are right in there. The
        // caller makes sure that objects fit the array.
        unsafe {
            let (from, to) = (address(self, start), address(to, place));
            core::ptr::copy(from as *const u8, to as *mut u8, count * size);
        }
    }

    /// Copies all fields to another object of the same class.
    pub fn copy_fields(self, to: Self) {
        assert!(
            self.class().is_same(to.class()),
            "the classes are different"
        );
        let mut offset = FIELDS;
        while offset < self.class().size {
            to.set(offset, self.get::<u32>(offset));
            offset += 4;
        }
    }
}

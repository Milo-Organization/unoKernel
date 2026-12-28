//! The memory for the objects of an app.
//!
//! Small objects are in blocks of cells that all have the same size. Large ones come
//! from the heap of this program. When a lot of new memory was used, everything that
//! can still be reached gets marked, and the rest is free again. Objects never move.
//!
//! Registers do not say whether they have an object or a number. So a number that
//! looks like an object keeps that one, which does no harm.

use super::class::{Class, Kind};
use super::object::{self, FIELDS, ITEMS, NULL, Object, lengthen};
use alloc::alloc::{alloc_zeroed, dealloc};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::alloc::Layout;

const BLOCK: usize = 32 * 1024;
/// How many blocks come from the kernel at once, in pages.
const PAGES: usize = 256;
/// Larger objects are on their own.
const LARGEST_CELL: usize = 4096;
const SIZES: [usize; 22] = [
    16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 256, 320, 448, 640, 1024, 1360, 2048,
    3264, 4096,
];
/// Cleaning up starts after this much was added at the earliest.
const LEAST_GROWTH: usize = 16 << 20;
const MARKED: u32 = 1;

struct Block {
    start: usize,
    /// Which of the sizes its cells have. `None` if nothing is in it.
    size: Option<usize>,
}

pub struct Heap {
    blocks: Vec<Block>,
    empty: Vec<usize>,
    /// The number of the block plus one, for each 32 KiB of memory.
    places: Vec<u32>,
    /// The first free cell of each size. Each has the next one in its second word.
    free: [u32; SIZES.len()],
    /// The smallest size that fits, for each multiple of eight bytes.
    fitting: [u8; LARGEST_CELL / 8 + 1],
    large: BTreeMap<u32, usize>,
    /// How many bytes were taken since the last cleaning, and when to do that again.
    pub new: usize,
    pub limit: usize,
    /// What was still there after the last one.
    pub used: usize,
    /// More than this is not allowed to be there.
    pub most: usize,
}

/// Goes through all that can be reached.
pub struct Marker {
    waiting: Vec<Object>,
    /// Objects that refer to something without keeping it.
    weak: Vec<Object>,
}

impl Marker {
    /// Keeps an object, and everything that it refers to.
    pub fn mark(&mut self, object: Object) {
        if !object.is_null() {
            let state = object.state();
            if state.get() & MARKED == 0 {
                state.set(state.get() | MARKED);
                self.waiting.push(object);
            }
        }
    }

    fn go_on(&mut self) {
        while let Some(object) = self.waiting.pop() {
            let class = object.class();
            // The object that stands for the class belongs to it.
            self.mark(class.object.get());
            match class.kind {
                Kind::Array(item) if !item.is_primitive() => {
                    for item in object.items::<Object>() {
                        self.mark(item.get());
                    }
                }
                Kind::Array(_) => {}
                _ => {
                    for &offset in &class.references {
                        self.mark(object.get(offset));
                    }
                    if class.weak.is_some() {
                        self.weak.push(object);
                    }
                }
            }
        }
    }
}

impl Default for Heap {
    fn default() -> Self {
        let size_for = |bytes: usize| SIZES.iter().position(|&size| size >= bytes);
        Self {
            blocks: Vec::new(),
            empty: Vec::new(),
            places: Vec::new(),
            free: [0; SIZES.len()],
            fitting: core::array::from_fn(|eighth| size_for(eighth * 8).unwrap_or(0) as u8),
            large: BTreeMap::new(),
            new: 0,
            limit: LEAST_GROWTH,
            used: 0,
            most: (uno::memory().0 as usize / 2).min(1 << 30),
        }
    }
}

fn large_layout(size: usize) -> Layout {
    Layout::from_size_align(size, 16).expect("no object is that large")
}

impl Heap {
    /// Room for an object, all zeros except for its class. Fails if there is no memory.
    fn allocate(&mut self, class: &'static Class, size: usize) -> Option<Object> {
        let taken;
        let object = if size > LARGEST_CELL {
            if size > self.most || self.is_full(size) {
                return None;
            }
            // SAFETY: the size is not zero.
            let address = unsafe { alloc_zeroed(large_layout(size)) } as usize;
            if address == 0 {
                return None;
            }
            let object = Object(object::shorten(address)?);
            self.large.insert(object.0, size);
            taken = size;
            object
        } else {
            let place = usize::from(self.fitting[size.div_ceil(8)]);
            if self.free[place] == 0 {
                if self.is_full(BLOCK) {
                    return None;
                }
                self.add_block(place)?;
            }
            let object = Object(self.free[place]);
            self.free[place] = object.state().get();
            taken = SIZES[place];
            // SAFETY: the cell was free, and has this size.
            unsafe { core::ptr::write_bytes(lengthen(object.0) as *mut u8, 0, taken) };
            object
        };
        self.new += taken;
        object.set(0, class.short());
        Some(object)
    }

    /// Whether there is no room for so many bytes more.
    pub fn is_full(&self, size: usize) -> bool {
        self.used + self.new + size > self.most
    }

    pub fn object(&mut self, class: &'static Class) -> Option<Object> {
        self.allocate(class, class.size as usize)
    }

    pub fn array(&mut self, class: &'static Class, length: usize) -> Option<Object> {
        let size = length.checked_mul(class.item_size())?;
        let object = self.allocate(class, size.checked_add(ITEMS as usize)?)?;
        object.set_length(length);
        Some(object)
    }

    fn add_block(&mut self, place: usize) -> Option<()> {
        if self.empty.is_empty() {
            let memory = uno::allocate(PAGES).ok()?;
            let (start, end) = (memory.as_ptr() as usize, memory.as_ptr_range().end as usize);
            let mut block = start.next_multiple_of(BLOCK);
            while block + BLOCK <= end {
                let short = object::shorten(block)?;
                let number = short as usize * 8 / BLOCK;
                if self.places.len() <= number {
                    self.places.resize(number + 1, 0);
                }
                self.empty.push(self.blocks.len());
                self.blocks.push(Block {
                    start: block,
                    size: None,
                });
                self.places[number] = self.blocks.len() as u32;
                block += BLOCK;
            }
        }
        let block = &mut self.blocks[self.empty.pop()?];
        block.size = Some(place);
        for cell in cells(block.start, SIZES[place]).rev() {
            cell.set(0, 0_u32);
            cell.state().set(self.free[place]);
            self.free[place] = cell.0;
        }
        Some(())
    }

    /// The object that a register refers to, if there is one.
    pub fn find(&self, register: u32) -> Option<Object> {
        if register == 0 {
            return None;
        }
        let distance = register as usize * 8;
        let number = self.places.get(distance / BLOCK).copied().unwrap_or(0);
        if number == 0 {
            return self
                .large
                .contains_key(&register)
                .then_some(Object(register));
        }
        let block = &self.blocks[number as usize - 1];
        let (size, offset) = (SIZES[block.size?], distance % BLOCK);
        let is_cell = offset.is_multiple_of(size) && offset + size <= BLOCK;
        // Free cells have no class.
        (is_cell && Object(register).get::<u32>(0) != 0).then_some(Object(register))
    }

    /// Frees everything that cannot be reached. The function marks where to start.
    pub fn clean(&mut self, start: impl FnOnce(&Self, &mut Marker)) {
        let mut marker = Marker {
            waiting: Vec::new(),
            weak: Vec::new(),
        };
        start(self, &mut marker);
        marker.go_on();
        for object in marker.weak {
            if let Some(offset) = object.class().weak {
                let other: Object = object.get(offset);
                if !other.is_null() && other.state().get() & MARKED == 0 {
                    object.set(offset, NULL);
                }
            }
        }
        self.used = 0;
        self.free = [0; SIZES.len()];
        for (number, block) in self.blocks.iter_mut().enumerate() {
            let Some(place) = block.size else { continue };
            let (before, mut count) = (self.free[place], 0);
            for cell in cells(block.start, SIZES[place]).rev() {
                let state = cell.state();
                if cell.get::<u32>(0) != 0 && state.get() & MARKED != 0 {
                    state.set(state.get() & !MARKED);
                    count += 1;
                } else {
                    cell.set(0, 0_u32);
                    state.set(self.free[place]);
                    self.free[place] = cell.0;
                }
            }
            if count == 0 {
                self.free[place] = before;
                block.size = None;
                self.empty.push(number);
            }
            self.used += count * SIZES[place];
        }
        let used = &mut self.used;
        self.large.retain(|&short, &mut size| {
            let state = Object(short).state();
            if state.get() & MARKED != 0 {
                state.set(state.get() & !MARKED);
                *used += size;
                return true;
            }
            // SAFETY: it came from `alloc_zeroed` with this size, and nothing has it.
            unsafe { dealloc(lengthen(short) as *mut u8, large_layout(size)) };
            false
        });
        self.new = 0;
        let left = self.most.saturating_sub(self.used);
        self.limit = (self.used / 2).max(LEAST_GROWTH).min(left / 2);
    }
}

/// All cells of a block.
fn cells(start: usize, size: usize) -> impl DoubleEndedIterator<Item = Object> {
    let short = object::shorten(start).expect("it had one before");
    (0..BLOCK / size).map(move |cell| Object(short + (cell * size / 8) as u32))
}

const _: () = assert!(FIELDS <= ITEMS);

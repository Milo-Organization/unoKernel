//! The physical memory allocator, which hands out 4 KiB frames.
//!
//! Two bitmaps hold one bit per frame, from address zero up to the end of the
//! highest usable memory. `managed` marks the frames this allocator owns and
//! never changes after `init`. `used` marks the frames that may not be handed
//! out. Memory is identity mapped, so the bitmaps sit in usable memory
//! themselves.

use crate::boot::uefi::{Firmware, MemoryKind, MemoryRegion};
use core::ops::Range;
use core::{ptr, slice};

pub const FRAME_SIZE: u64 = 4096;

/// Memory below 1 MiB is kept back, because other CPUs have to start there.
const FIRST_FRAME: u64 = 0x10_0000 / FRAME_SIZE;

/// Some devices cannot use memory above this, which is at 4 GiB.
const LOW_FRAMES: u64 = (1 << 32) / FRAME_SIZE;

/// x86_64 physical addresses have at most 52 bits.
const MAX_FRAMES: u64 = (1 << 52) / FRAME_SIZE;

/// One frame of physical memory, owned by whoever holds this value. It cannot
/// be copied, so it cannot be freed twice by accident. Dropping it without
/// calling `free` leaks the memory.
#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub struct Frame(u64);

impl Frame {
    pub fn address(&self) -> u64 {
        self.0
    }

    /// # Safety
    /// This must be the address of a frame that was allocated and is not free,
    /// and nobody else may hold that frame.
    pub unsafe fn from_address(address: u64) -> Self {
        Self(address)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum InitError {
    AlreadyInitialized,
    /// A usable region reaches past the end of the physical address space.
    InvalidRegion,
    /// There is no usable memory at or above 1 MiB.
    NoUsableMemory,
    /// No free region is big enough for the bitmaps.
    NoRoomForBitmap,
}

#[derive(Debug, PartialEq, Eq)]
pub struct AlreadyReclaimed;

pub struct FrameAllocator {
    managed: &'static mut [u64],
    used: &'static mut [u64],
    /// The word of `used` where the next search starts.
    hint: usize,
    /// The same for memory below 4 GiB.
    low_hint: usize,
    free: usize,
    total: usize,
    reclaimed: bool,
}

impl FrameAllocator {
    pub const fn new() -> Self {
        Self {
            managed: &mut [],
            used: &mut [],
            hint: 0,
            low_hint: 0,
            free: 0,
            total: 0,
            reclaimed: false,
        }
    }

    /// Takes over the free regions. Regions may come in any order and may
    /// overlap. Memory that is listed as both free and not is left alone.
    ///
    /// # Safety
    /// Free regions must be unused, writable and identity mapped, except where
    /// a region of another kind overlaps them. They belong to the allocator from
    /// now on.
    pub unsafe fn init(
        &mut self,
        regions: impl Iterator<Item = MemoryRegion> + Clone,
    ) -> Result<(), InitError> {
        if !self.used.is_empty() {
            return Err(InitError::AlreadyInitialized);
        }

        let mut limit = 0;
        for region in regions.clone().filter(can_become_free) {
            limit = limit.max(usable_span(&region)?.end);
        }
        if limit <= FIRST_FRAME {
            return Err(InitError::NoUsableMemory);
        }

        let size = bitmap_frames(limit);
        let start = find_room(regions.clone(), size)?;
        let words = bitmap_words(limit);
        let base = (start * FRAME_SIZE) as *mut u64;
        // SAFETY: `find_room` returned usable memory that is big enough for both
        // bitmaps, and the caller gives that memory to us for good.
        let (managed, used) = unsafe {
            ptr::write_bytes(base, 0, 2 * words);
            slice::from_raw_parts_mut(base, 2 * words).split_at_mut(words)
        };

        for region in regions.clone().filter(is_free) {
            let span = usable_span(&region)?;
            set_bits(managed, span.start.max(FIRST_FRAME)..span.end, true);
        }
        for region in regions.filter(|r| !is_free(r)) {
            let span = reserved_span(&region);
            set_bits(managed, span.start..span.end.min(limit), false);
        }
        // Counting bits, not region sizes, keeps overlaps from counting twice.
        self.total = count_bits(managed);

        // The bitmaps' own frames can never be freed.
        set_bits(managed, start..start + size, false);
        self.free = self.total - size as usize;
        for (used, managed) in used.iter_mut().zip(managed.iter()) {
            *used = !*managed;
        }
        self.managed = managed;
        self.used = used;
        Ok(())
    }

    /// Takes over the reclaimable regions as well. `regions` must be the same
    /// list that `init` got.
    ///
    /// # Safety
    /// Nothing may use the reclaimable regions any more, and they must be
    /// writable and identity mapped, except where they overlap other regions.
    pub unsafe fn reclaim(
        &mut self,
        regions: impl Iterator<Item = MemoryRegion> + Clone,
    ) -> Result<(), AlreadyReclaimed> {
        // Doing this twice would free frames that are in use by then.
        if core::mem::replace(&mut self.reclaimed, true) {
            return Err(AlreadyReclaimed);
        }
        let limit = self.managed.len() as u64 * 64;
        // `init` refused lists with spans that are not valid.
        let spans = regions
            .clone()
            .filter(|r| r.kind == MemoryKind::Reclaimable)
            .filter_map(|r| usable_span(&r).ok())
            .map(|span| span.start.max(FIRST_FRAME)..span.end.min(limit));

        // None of these are managed yet, because `init` left them out. They
        // still count as used, so the difference is what to free.
        let before = count_bits(self.managed);
        for span in spans.clone() {
            set_bits(self.managed, span, true);
        }
        for region in regions.filter(|r| !can_become_free(r)) {
            let span = reserved_span(&region);
            set_bits(self.managed, span.start..span.end.min(limit), false);
        }
        let added = count_bits(self.managed) - before;
        for span in spans {
            set_bits(self.used, span, false);
        }
        for (used, managed) in self.used.iter_mut().zip(self.managed.iter()) {
            *used |= !*managed;
        }
        self.free += added;
        self.total += added;
        // Use memory above 4 GiB first, if there is any. The rest is precious,
        // because every device can use it.
        let low_words = (LOW_FRAMES / 64) as usize;
        if self.managed.len() > low_words {
            self.low_hint = self.hint;
            self.hint = low_words;
        }
        Ok(())
    }

    /// Is this memory for the kernel and programs to use?
    pub fn owns(&self, address: u64) -> bool {
        let frame = address / FRAME_SIZE;
        let word = self.managed.get((frame / 64) as usize);
        word.is_some_and(|word| word >> (frame % 64) & 1 != 0)
    }

    /// Returns a frame with unspecified contents, or `None` if memory is full.
    pub fn allocate(&mut self) -> Option<Frame> {
        if self.free == 0 {
            return None;
        }
        let word = self.find(self.hint, self.used.len())?;
        self.hint = word;
        Some(self.take(word))
    }

    /// The same for a frame below 4 GiB.
    pub fn allocate_low(&mut self) -> Option<Frame> {
        let end = self.used.len().min((LOW_FRAMES / 64) as usize);
        let word = self.find(self.low_hint.min(end), end)?;
        self.low_hint = word;
        Some(self.take(word))
    }

    /// Takes several frames below 4 GiB that follow each other, and returns the
    /// first one. Each of them can be freed on its own.
    pub fn allocate_low_block(&mut self, count: usize) -> Option<Frame> {
        let end = self.used.len().min((LOW_FRAMES / 64) as usize) as u64 * 64;
        let mut start = FIRST_FRAME;
        for number in FIRST_FRAME..end {
            if self.used[(number / 64) as usize] & 1 << (number % 64) != 0 {
                start = number + 1;
            } else if number + 1 - start == count as u64 {
                set_bits(self.used, start..number + 1, true);
                self.free -= count;
                return Some(Frame(start * FRAME_SIZE));
            }
        }
        None
    }

    /// Finds a word with a free frame. Continuing where the last search ended
    /// skips the memory that filled up earlier. Freed frames behind the hint are
    /// found after wrapping.
    fn find(&self, hint: usize, end: usize) -> Option<usize> {
        (hint..end)
            .chain(0..hint)
            .find(|&word| self.used[word] != u64::MAX)
    }

    fn take(&mut self, word: usize) -> Frame {
        let bit = self.used[word].trailing_ones();
        self.used[word] |= 1 << bit;
        self.free -= 1;
        Frame((word as u64 * 64 + u64::from(bit)) * FRAME_SIZE)
    }

    /// Takes a frame back. Panics if it is already free or was never ours.
    pub fn free(&mut self, frame: Frame) {
        if let Err(problem) = self.release(frame.address()) {
            panic!("cannot free frame {:#x}: {problem}", frame.address());
        }
    }

    /// The checked part of `free`, kept apart so that tests can see it fail.
    fn release(&mut self, address: u64) -> Result<(), &'static str> {
        let number = address / FRAME_SIZE;
        let word = (number / 64) as usize;
        let mask = 1 << (number % 64);
        if self.managed.get(word).is_none_or(|bits| bits & mask == 0) {
            return Err("not managed by this allocator");
        }
        if self.used[word] & mask == 0 {
            return Err("already free");
        }
        self.used[word] &= !mask;
        self.free += 1;
        Ok(())
    }

    pub fn free_frames(&self) -> usize {
        self.free
    }

    /// All usable frames at or above 1 MiB, including those in use.
    pub fn total_frames(&self) -> usize {
        self.total
    }
}

fn is_free(region: &MemoryRegion) -> bool {
    region.kind == MemoryKind::Free
}

fn can_become_free(region: &MemoryRegion) -> bool {
    matches!(region.kind, MemoryKind::Free | MemoryKind::Reclaimable)
}

fn count_bits(words: &[u64]) -> usize {
    words.iter().map(|word| word.count_ones() as usize).sum()
}

/// The frame numbers that lie completely inside a region we can use.
fn usable_span(region: &MemoryRegion) -> Result<Range<u64>, InitError> {
    if region.pages == 0 {
        return Ok(0..0);
    }
    let end = region
        .pages
        .checked_mul(FRAME_SIZE)
        .and_then(|bytes| region.start.checked_add(bytes))
        .map(|end| end / FRAME_SIZE)
        .filter(|&end| end <= MAX_FRAMES)
        .ok_or(InitError::InvalidRegion)?;
    Ok(region.start.div_ceil(FRAME_SIZE)..end)
}

/// The frame numbers touched by a region to keep away from. Nonsense sizes are
/// cut off rather than refused, which only makes us keep away from more memory.
fn reserved_span(region: &MemoryRegion) -> Range<u64> {
    if region.pages == 0 {
        return 0..0;
    }
    let bytes = region.pages.saturating_mul(FRAME_SIZE);
    let end = region.start.saturating_add(bytes).div_ceil(FRAME_SIZE);
    region.start / FRAME_SIZE..end
}

/// The length of one bitmap that covers `limit` frames.
fn bitmap_words(limit: u64) -> usize {
    limit.div_ceil(64) as usize
}

/// The number of frames that both bitmaps take up together.
fn bitmap_frames(limit: u64) -> u64 {
    (2 * bitmap_words(limit) as u64 * 8).div_ceil(FRAME_SIZE)
}

/// Finds `size` usable frames in a row and returns the first frame number.
fn find_room(
    regions: impl Iterator<Item = MemoryRegion> + Clone,
    size: u64,
) -> Result<u64, InitError> {
    for region in regions.clone().filter(is_free) {
        let span = usable_span(&region)?;
        let mut start = span.start.max(FIRST_FRAME);
        // Step past reserved regions that overlap this one.
        while let Some(blocker) = regions
            .clone()
            .filter(|r| !is_free(r))
            .map(|r| reserved_span(&r))
            .find(|b| b.start < start + size && start < b.end)
        {
            start = blocker.end;
        }
        if start + size <= span.end {
            return Ok(start);
        }
    }
    Err(InitError::NoRoomForBitmap)
}

/// Sets or clears a range of bits, a word at a time. Does nothing if the range
/// is empty or backwards.
fn set_bits(words: &mut [u64], range: Range<u64>, value: bool) {
    let mut bit = range.start;
    while bit < range.end {
        let offset = bit % 64;
        let count = (64 - offset).min(range.end - bit);
        let mask = (u64::MAX >> (64 - count)) << offset;
        let word = &mut words[(bit / 64) as usize];
        if value {
            *word |= mask;
        } else {
            *word &= !mask;
        }
        bit += count;
    }
}

/// More than 64, so that the test frames need more than one word of a bitmap.
const TEST_FRAMES: usize = 80;

/// Panics if the allocator misbehaves, and leaves it as it was otherwise.
pub fn self_test(frames: &mut FrameAllocator) {
    let (free, hints) = (frames.free, (frames.hint, frames.low_hint));
    // One of the tests needs memory that is not too far up.
    if frames.managed.len() > (LOW_FRAMES / 64) as usize {
        frames.hint = frames.low_hint;
    }
    let hint = frames.hint;
    let held: [Frame; TEST_FRAMES] =
        core::array::from_fn(|_| frames.allocate().expect("too little memory to test"));
    assert_eq!(frames.free_frames(), free - TEST_FRAMES);

    for (i, frame) in held.iter().enumerate() {
        assert!(frame.address().is_multiple_of(FRAME_SIZE));
        assert!(frame.address() >= 0x10_0000);
        assert!(!held[..i].contains(frame), "a frame was handed out twice");
    }
    // Fill every frame before checking any, to notice frames that share memory.
    for frame in &held {
        for word in test_words(frame) {
            // SAFETY: we own the frame, and it is identity mapped.
            unsafe { word.write_volatile(!(word as u64)) };
        }
    }
    held.iter().for_each(check_test_words);

    test_bad_regions();
    test_messy_regions(&held);

    let first = held[0].address();
    for frame in held {
        frames.free(frame);
    }
    assert_eq!(frames.free_frames(), free);

    // Searching from the same place again has to find the same frame.
    frames.hint = hint;
    let again = frames.allocate().expect("freed frames are available");
    assert_eq!(again.address(), first);
    frames.free(again);
    let low = frames.allocate_low().expect("a low frame is free");
    assert!(low.address() < 1 << 32);
    frames.free(low);
    // More than one word of a bitmap, and nobody else may have any of it.
    let block = frames.allocate_low_block(TEST_FRAMES);
    let block = block.expect("a low block is free").address();
    assert!(block + TEST_FRAMES as u64 * FRAME_SIZE <= 1 << 32);
    assert_eq!(frames.free_frames(), free - TEST_FRAMES);
    for number in 0..TEST_FRAMES as u64 {
        assert_eq!(frames.release(block + number * FRAME_SIZE), Ok(()));
    }
    assert!(frames.allocate_low_block(1 << 20).is_none());
    (frames.hint, frames.low_hint) = hints;
    assert_eq!(frames.free_frames(), free);
}

fn test_words(frame: &Frame) -> impl Iterator<Item = *mut u64> {
    let end = frame.address() + FRAME_SIZE;
    (frame.address()..end)
        .step_by(8)
        .map(|address| address as *mut u64)
}

/// Panics if something wrote to the frame since the test filled it.
fn check_test_words(frame: &Frame) {
    for word in test_words(frame) {
        // SAFETY: the test owns the frame, and it is identity mapped.
        assert_eq!(unsafe { word.read_volatile() }, !(word as u64));
    }
}

fn region(first_frame: u64, pages: u64, kind: MemoryKind) -> MemoryRegion {
    MemoryRegion {
        start: first_frame * FRAME_SIZE,
        pages,
        kind,
        used_by: Firmware::Nothing,
    }
}

/// Region lists that `init` has to refuse.
fn test_bad_regions() {
    let refuse = |regions: &[MemoryRegion], error: InitError| {
        let mut frames = FrameAllocator::new();
        // SAFETY: `init` refuses these lists before it touches any memory.
        let result = unsafe { frames.init(regions.iter().copied()) };
        assert_eq!(result, Err(error));
        assert!(frames.allocate().is_none());
        assert_eq!((frames.free_frames(), frames.total_frames()), (0, 0));
    };
    let low = region(0, FIRST_FRAME, MemoryKind::Free);
    let last_page = region(u64::MAX / FRAME_SIZE, 1, MemoryKind::Free);
    refuse(&[], InitError::NoUsableMemory);
    refuse(&[low], InitError::NoUsableMemory);
    refuse(
        &[region(FIRST_FRAME, 9, MemoryKind::InUse)],
        InitError::NoUsableMemory,
    );
    refuse(&[low, last_page], InitError::InvalidRegion);
    refuse(
        &[region(1, u64::MAX, MemoryKind::Free)],
        InitError::InvalidRegion,
    );
    let reclaimable = |start, pages| region(start, pages, MemoryKind::Reclaimable);
    refuse(&[reclaimable(FIRST_FRAME, 9)], InitError::NoRoomForBitmap);
    refuse(
        &[
            region(FIRST_FRAME, 9, MemoryKind::Free),
            reclaimable(1, u64::MAX),
        ],
        InitError::InvalidRegion,
    );
    // One frame cannot hold the bitmaps needed to reach that far.
    refuse(
        &[region(1 << 28, 1, MemoryKind::Free)],
        InitError::NoRoomForBitmap,
    );
}

/// Runs a second allocator on borrowed frames, described by an untidy list.
fn test_messy_regions(borrowed: &[Frame; TEST_FRAMES]) {
    let base = borrowed[0].address() / FRAME_SIZE;
    let in_a_row = (base..)
        .zip(borrowed)
        .all(|(number, frame)| frame.address() == number * FRAME_SIZE);
    // Test machines always have this much. Skipping the test instead would hide
    // an allocator that leaves gaps.
    assert!(in_a_row, "the test needs frames in a row");
    let bitmap = bitmap_frames(base + 76);
    assert!(bitmap <= 6, "the test needs frames at a lower address");
    let half_a_frame_later = |region: MemoryRegion| MemoryRegion {
        start: region.start + FRAME_SIZE / 2,
        ..region
    };

    let regions = [
        region(base + 72, 4, MemoryKind::Free),
        region(0, FIRST_FRAME, MemoryKind::Free),
        region(base, 6, MemoryKind::Free),
        region(base + 4, 3, MemoryKind::Free),
        // The bitmaps would go into the first of these if it were not reserved.
        region(base + 72, 1, MemoryKind::InUse),
        region(base + 74, 1, MemoryKind::InUse),
        // Frames 20, 22 and 23 have to wait, and 21 is reserved for good.
        region(base + 20, 4, MemoryKind::Reclaimable),
        region(base + 21, 1, MemoryKind::InUse),
        region(base + 23, 3, MemoryKind::Free),
        // Only whole frames are usable, but touching a frame reserves it.
        half_a_frame_later(region(base + 10, 6, MemoryKind::Free)),
        half_a_frame_later(region(base + 12, 1, MemoryKind::InUse)),
        region(u64::MAX / FRAME_SIZE, 0, MemoryKind::Free),
        region(1 << 50, u64::MAX, MemoryKind::InUse),
    ];
    let expected =
        [0, 1, 2, 3, 4, 5, 6, 11, 14, 15, 24, 25, 73, 75].map(|i| (base + i) * FRAME_SIZE);

    let mut frames = FrameAllocator::new();
    // SAFETY: `init` only writes to the bitmaps, which it puts in the borrowed
    // frames, since the other usable region is below 1 MiB.
    unsafe {
        assert_eq!(frames.init(regions.iter().copied()), Ok(()));
        assert_eq!(
            frames.init(regions.iter().copied()),
            Err(InitError::AlreadyInitialized)
        );
    }
    let free = expected.len() - bitmap as usize;
    assert_eq!(frames.total_frames(), expected.len());
    assert_eq!(frames.free_frames(), free);

    // Use up everything. Each expected frame comes out once, except for those
    // that hold the bitmaps.
    let mut seen = [false; 14];
    for _ in 0..free {
        let frame = frames.allocate().expect("a frame is free");
        let index = expected.iter().position(|&a| a == frame.address());
        let index = index.expect("the frame is usable");
        assert!(!seen[index], "a frame was handed out twice");
        seen[index] = true;
    }
    assert!(frames.allocate().is_none());
    assert_eq!(frames.free_frames(), 0);

    for (&address, &seen) in expected.iter().zip(&seen) {
        if seen {
            assert_eq!(frames.release(address), Ok(()));
            assert_eq!(frames.release(address), Err("already free"));
            // It is the only free frame, so it has to come back.
            assert_eq!(frames.allocate(), Some(Frame(address)));
        } else {
            assert_eq!(
                frames.release(address),
                Err("not managed by this allocator")
            );
        }
    }
    // Low memory, a gap, a reserved frame, and an address past the bitmaps.
    for number in [0, base + 7, base + 74, MAX_FRAMES] {
        assert!(frames.release(number * FRAME_SIZE).is_err());
    }
    // SAFETY: the test owns the reclaimable frames.
    unsafe {
        assert_eq!(frames.reclaim(regions.iter().copied()), Ok(()));
        assert_eq!(
            frames.reclaim(regions.iter().copied()),
            Err(AlreadyReclaimed)
        );
    }
    assert_eq!(frames.free_frames(), 3);
    assert_eq!(frames.total_frames(), expected.len() + 3);
    let mut reclaimed = [0; 3].map(|_| frames.allocate().expect("a frame is free").address());
    reclaimed.sort_unstable();
    assert_eq!(reclaimed, [20, 22, 23].map(|i| (base + i) * FRAME_SIZE));
    assert!(frames.allocate().is_none());

    // The bitmaps may only have gone into usable frames.
    borrowed
        .iter()
        .filter(|frame| !expected.contains(&frame.address()))
        .for_each(check_test_words);
    assert_eq!(frames.free_frames(), 0);
}

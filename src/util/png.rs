//! Reads PNG pictures. They come out row by row, from top to bottom, so there
//! never has to be room for a whole one.
//!
//! This follows the PNG specification and RFC 1951. It knows all kinds of
//! pixels, but not pictures that are interlaced.

use super::checksum::Checksum;

pub const MAX_WIDTH: usize = 4096;
const MAX_HEIGHT: usize = 4096;
/// How far back compressed data can refer to.
const WINDOW_SIZE: usize = 32 * 1024;
/// The largest pixels have 16 bits for each of 4 parts.
const MAX_PIXEL: usize = 8;

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const DAMAGED: &str = "it is damaged";

type Result<T> = core::result::Result<T, &'static str>;

/// Red, green, blue, and how solid it is.
pub type Pixel = [u8; 4];

/// The memory that reading a picture takes.
pub struct Workspace {
    window: [u8; WINDOW_SIZE],
    /// The row that is being read, and the one before.
    rows: [[u8; MAX_WIDTH * MAX_PIXEL]; 2],
    pixels: [Pixel; MAX_WIDTH],
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspace {
    pub const fn new() -> Self {
        Self {
            window: [0; WINDOW_SIZE],
            rows: [[0; MAX_WIDTH * MAX_PIXEL]; 2],
            pixels: [[0; 4]; MAX_WIDTH],
        }
    }
}

/// The parts of a file. Each has a kind and a checksum.
#[derive(Clone)]
struct Chunks<'a>(&'a [u8]);

impl<'a> Chunks<'a> {
    fn next(&mut self) -> Result<([u8; 4], &'a [u8])> {
        let (length, rest) = self.0.split_first_chunk().ok_or(DAMAGED)?;
        let length = u32::from_be_bytes(*length) as usize;
        let (kind, rest) = rest.split_first_chunk().ok_or(DAMAGED)?;
        let (data, rest) = rest.split_at_checked(length).ok_or(DAMAGED)?;
        let (checksum, rest) = rest.split_first_chunk().ok_or(DAMAGED)?;
        if Checksum::new().add(kind).add(data).finish() != u32::from_be_bytes(*checksum) {
            return Err(DAMAGED);
        }
        self.0 = rest;
        Ok((*kind, data))
    }
}

#[derive(Clone, Copy)]
enum Color {
    Gray,
    Rgb,
    Palette,
    GrayAlpha,
    Rgba,
}

/// A picture that has not been read yet, but is known to be complete.
pub struct Picture<'a> {
    pub width: usize,
    pub height: usize,
    color: Color,
    /// Bits for each part of a pixel.
    depth: usize,
    palette: &'a [[u8; 3]],
    /// How solid the colors of the palette are. The rest is fully solid.
    palette_alpha: &'a [u8],
    chunks: Chunks<'a>,
}

impl<'a> Picture<'a> {
    pub fn new(file: &'a [u8]) -> Result<Self> {
        let chunks = file.strip_prefix(SIGNATURE).ok_or("it is not a PNG file")?;
        let mut chunks = Chunks(chunks);
        let (kind, header) = chunks.next()?;
        let header: &[u8; 13] = header.try_into().map_err(|_| DAMAGED)?;
        if kind != *b"IHDR" {
            return Err(DAMAGED);
        }
        let [a, b, c, d, e, f, g, h, depth, color, _, _, interlaced] = *header;
        let width = u32::from_be_bytes([a, b, c, d]) as usize;
        let height = u32::from_be_bytes([e, f, g, h]) as usize;
        if !(1..=MAX_WIDTH).contains(&width) || !(1..=MAX_HEIGHT).contains(&height) {
            return Err("it is too large");
        }
        if interlaced != 0 {
            return Err("it is interlaced");
        }
        let color = match (color, depth) {
            (0, 1 | 2 | 4 | 8 | 16) => Color::Gray,
            (2, 8 | 16) => Color::Rgb,
            (3, 1 | 2 | 4 | 8) => Color::Palette,
            (4, 8 | 16) => Color::GrayAlpha,
            (6, 8 | 16) => Color::Rgba,
            _ => return Err(DAMAGED),
        };
        let mut picture = Self {
            width,
            height,
            color,
            depth: depth.into(),
            palette: &[],
            palette_alpha: &[],
            chunks: chunks.clone(),
        };
        loop {
            match chunks.next()? {
                (kind, data) if kind == *b"PLTE" => picture.palette = data.as_chunks().0,
                (kind, data) if kind == *b"tRNS" => picture.palette_alpha = data,
                (kind, _) if kind == *b"IEND" => return Ok(picture),
                _ => {}
            }
        }
    }

    /// Reads all of it, and calls `each` for every row.
    pub fn read(&self, workspace: &mut Workspace, mut each: impl FnMut(&[Pixel])) -> Result<()> {
        let parts = match self.color {
            Color::Gray | Color::Palette => 1,
            Color::GrayAlpha => 2,
            Color::Rgb => 3,
            Color::Rgba => 4,
        };
        let length = (self.width * parts * self.depth).div_ceil(8);
        // The byte at the same place in the pixel before is this far away.
        let step = (parts * self.depth).div_ceil(8);
        let Workspace {
            window,
            rows: [first, second],
            pixels,
        } = workspace;
        let (mut row, mut above) = (&mut first[..length], &mut second[..length]);
        above.fill(0);

        let (mut filter, mut place, mut rows_left) = (None, 0, self.height);
        inflate(&mut Bits::new(self.chunks.clone()), window, |byte| {
            if rows_left == 0 {
                return Err(DAMAGED);
            }
            let Some(kind) = filter else {
                filter = Some(byte);
                return Ok(());
            };
            let left = if place < step { 0 } else { row[place - step] };
            let guess = match kind {
                0 => 0,
                1 => left,
                2 => above[place],
                3 => left.midpoint(above[place]),
                4 if place < step => above[place],
                4 => closest(left, above[place], above[place - step]),
                _ => return Err(DAMAGED),
            };
            row[place] = byte.wrapping_add(guess);
            place += 1;
            if place == length {
                for (x, pixel) in pixels[..self.width].iter_mut().enumerate() {
                    *pixel = self.pixel(row, x, parts);
                }
                each(&pixels[..self.width]);
                core::mem::swap(&mut row, &mut above);
                (filter, place) = (None, 0);
                rows_left -= 1;
            }
            Ok(())
        })?;
        if rows_left == 0 { Ok(()) } else { Err(DAMAGED) }
    }

    fn pixel(&self, row: &[u8], x: usize, parts: usize) -> Pixel {
        let part = |index: usize| {
            let index = x * parts + index;
            match self.depth {
                8 => row[index],
                // The lower half makes no difference on the screen.
                16 => row[index * 2],
                depth => {
                    let shift = 8 - depth - index * depth % 8;
                    row[index * depth / 8] >> shift & ((1 << depth) - 1)
                }
            }
        };
        match self.color {
            Color::Gray => {
                let brightest = if self.depth < 8 {
                    (1 << self.depth) - 1
                } else {
                    255
                };
                let gray = part(0) * (255 / brightest);
                [gray, gray, gray, 255]
            }
            Color::GrayAlpha => [part(0), part(0), part(0), part(1)],
            Color::Rgb => [part(0), part(1), part(2), 255],
            Color::Rgba => [part(0), part(1), part(2), part(3)],
            Color::Palette => {
                let index = usize::from(part(0));
                let [red, green, blue] = self.palette.get(index).copied().unwrap_or_default();
                let alpha = self.palette_alpha.get(index).copied().unwrap_or(255);
                [red, green, blue, alpha]
            }
        }
    }
}

/// Picks whichever is closest to `left + above - corner`.
fn closest(left: u8, above: u8, corner: u8) -> u8 {
    let [a, b, c] = [left, above, corner].map(i32::from);
    let [to_a, to_b, to_c] = [b - c, a - c, a + b - 2 * c].map(i32::abs);
    if to_a <= to_b && to_a <= to_c {
        left
    } else if to_b <= to_c {
        above
    } else {
        corner
    }
}

/// The compressed data, which can be spread over several chunks.
struct Bits<'a> {
    chunks: Chunks<'a>,
    current: &'a [u8],
    /// Bits that are next, starting with the lowest.
    buffer: u32,
    count: u32,
}

impl<'a> Bits<'a> {
    fn new(chunks: Chunks<'a>) -> Self {
        Self {
            chunks,
            current: &[],
            buffer: 0,
            count: 0,
        }
    }

    fn next_byte(&mut self) -> Option<u8> {
        loop {
            if let Some((&byte, rest)) = self.current.split_first() {
                self.current = rest;
                return Some(byte);
            }
            let (kind, data) = self.chunks.next().ok()?;
            if kind == *b"IDAT" {
                self.current = data;
            }
        }
    }

    /// Makes up to 16 bits available, if there still are that many.
    fn fill(&mut self, count: u32) {
        while self.count < count {
            let Some(byte) = self.next_byte() else { return };
            self.buffer |= u32::from(byte) << self.count;
            self.count += 8;
        }
    }

    fn skip(&mut self, count: u32) -> Result<()> {
        self.count = self.count.checked_sub(count).ok_or(DAMAGED)?;
        self.buffer >>= count;
        Ok(())
    }

    fn take(&mut self, count: u32) -> Result<usize> {
        self.fill(count);
        let value = self.buffer & ((1 << count) - 1);
        self.skip(count)?;
        Ok(value as usize)
    }
}

const LONGEST_CODE: usize = 15;
/// Codes up to this length are looked up in one step.
const FAST_BITS: usize = 9;

/// Which codes stand for which symbols. Common symbols have short codes.
struct Codes {
    /// How many codes there are of each length.
    counts: [u16; LONGEST_CODE + 1],
    /// All symbols, in the order of their codes.
    symbols: [u16; 288],
    /// The length and symbol for whatever starts with a short code.
    fast: [u16; 1 << FAST_BITS],
}

impl Codes {
    fn new(lengths: &[u8]) -> Result<Self> {
        let mut codes = Self {
            counts: [0; LONGEST_CODE + 1],
            symbols: [0; 288],
            fast: [0; 1 << FAST_BITS],
        };
        for &length in lengths {
            codes.counts[usize::from(length)] += 1;
        }
        codes.counts[0] = 0;
        let mut starts = [0; LONGEST_CODE + 2];
        let mut next_code = [0; LONGEST_CODE + 2];
        for length in 1..=LONGEST_CODE {
            let count = codes.counts[length];
            starts[length + 1] = starts[length] + count;
            if u32::from(next_code[length]) + u32::from(count) > 1 << length {
                return Err(DAMAGED);
            }
            next_code[length + 1] = (next_code[length] + count) << 1;
        }
        for (symbol, &length) in lengths.iter().enumerate() {
            let length = usize::from(length);
            if length == 0 {
                continue;
            }
            codes.symbols[usize::from(starts[length])] = symbol as u16;
            starts[length] += 1;
            let code = next_code[length];
            next_code[length] += 1;
            if length <= FAST_BITS {
                // Codes start with their highest bit, unlike everything else.
                let code = usize::from(code.reverse_bits() >> (16 - length));
                for place in (code..1 << FAST_BITS).step_by(1 << length) {
                    codes.fast[place] = (length << FAST_BITS | symbol) as u16;
                }
            }
        }
        Ok(codes)
    }

    fn read(&self, bits: &mut Bits) -> Result<usize> {
        bits.fill(LONGEST_CODE as u32);
        let fast = self.fast[bits.buffer as usize % (1 << FAST_BITS)];
        if fast != 0 {
            bits.skip(u32::from(fast) >> FAST_BITS)?;
            return Ok(usize::from(fast) % (1 << FAST_BITS));
        }
        let (mut code, mut first, mut index) = (0, 0, 0);
        for length in 1..=LONGEST_CODE {
            code |= bits.buffer >> (length - 1) & 1;
            let count = u32::from(self.counts[length]);
            if code < first + count {
                bits.skip(length as u32)?;
                return Ok(self.symbols[(index + code - first) as usize].into());
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(DAMAGED)
    }
}

/// How long repeated parts are, and how many more bits say the rest.
const LENGTHS: [(u16, u8); 29] = {
    let mut lengths = steps(3, 2);
    lengths[28] = (258, 0);
    lengths
};
const DISTANCES: [(u16, u8); 30] = steps(1, 1);

/// Starts with single steps. After that, every `1 << bits` entries have twice as
/// much room as the ones before.
const fn steps<const COUNT: usize>(first: u16, bits: usize) -> [(u16, u8); COUNT] {
    let mut table = [(0, 0); COUNT];
    let (mut next, mut i) = (first as u32, 0);
    while i < COUNT {
        let extra = (i >> bits).saturating_sub(1);
        table[i] = (next as u16, extra as u8);
        next += 1 << extra;
        i += 1;
    }
    table
}

/// Unpacks data, and calls `emit` for every byte.
fn inflate(
    bits: &mut Bits,
    window: &mut [u8; WINDOW_SIZE],
    mut emit: impl FnMut(u8) -> Result<()>,
) -> Result<()> {
    const METHOD: usize = 8;
    /// The end of a block.
    const END: usize = 256;

    if bits.take(16)? & 0x200F != METHOD {
        return Err(DAMAGED);
    }
    let mut written = 0;
    let mut write = |window: &mut [u8; WINDOW_SIZE], written: &mut usize, byte| {
        window[*written % WINDOW_SIZE] = byte;
        *written += 1;
        emit(byte)
    };
    loop {
        let is_last = bits.take(1)? == 1;
        let (symbols, distances) = match bits.take(2)? {
            0 => {
                bits.skip(bits.count % 8)?;
                let length = bits.take(16)?;
                if bits.take(16)? != length ^ 0xFFFF {
                    return Err(DAMAGED);
                }
                for _ in 0..length {
                    let byte = bits.take(8)? as u8;
                    write(window, &mut written, byte)?;
                }
                if is_last {
                    return Ok(());
                }
                continue;
            }
            1 => {
                let mut lengths = [8; 288];
                lengths[144..256].fill(9);
                lengths[256..280].fill(7);
                (Codes::new(&lengths)?, Codes::new(&[5; 30])?)
            }
            2 => read_codes(bits)?,
            _ => return Err(DAMAGED),
        };
        loop {
            let symbol = symbols.read(bits)?;
            if symbol < END {
                write(window, &mut written, symbol as u8)?;
                continue;
            }
            if symbol == END {
                break;
            }
            let &(length, extra) = LENGTHS.get(symbol - END - 1).ok_or(DAMAGED)?;
            let length = usize::from(length) + bits.take(extra.into())?;
            let &(distance, extra) = DISTANCES.get(distances.read(bits)?).ok_or(DAMAGED)?;
            let distance = usize::from(distance) + bits.take(extra.into())?;
            if distance > written {
                return Err(DAMAGED);
            }
            for _ in 0..length {
                let byte = window[(written - distance) % WINDOW_SIZE];
                write(window, &mut written, byte)?;
            }
        }
        if is_last {
            return Ok(());
        }
    }
}

/// Reads the codes that a block uses, which are packed themselves.
fn read_codes(bits: &mut Bits) -> Result<(Codes, Codes)> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let symbols = bits.take(5)? + 257;
    let total = symbols + bits.take(5)? + 1;
    let count = bits.take(4)? + 4;
    if symbols > 286 {
        return Err(DAMAGED);
    }
    let mut lengths = [0; 19];
    for &place in &ORDER[..count] {
        lengths[place] = bits.take(3)? as u8;
    }
    let codes = Codes::new(&lengths)?;

    let mut lengths = [0; 286 + 32];
    let mut done = 0;
    while done < total {
        let (length, times) = match codes.read(bits)? {
            length @ 0..16 => (length as u8, 1),
            16 => {
                let before = done.checked_sub(1).ok_or(DAMAGED)?;
                (lengths[before], 3 + bits.take(2)?)
            }
            17 => (0, 3 + bits.take(3)?),
            _ => (0, 11 + bits.take(7)?),
        };
        lengths[..total]
            .get_mut(done..done + times)
            .ok_or(DAMAGED)?
            .fill(length);
        done += times;
    }
    Ok((
        Codes::new(&lengths[..symbols])?,
        Codes::new(&lengths[symbols..total])?,
    ))
}

/// Files with the width, height, and checksum of the pixels that are in them.
const TEST_PICTURES: [(&[u8], usize, usize, u32); 8] = [
    (
        include_bytes!("../../assets/test/rgba.png"),
        11,
        10,
        0xc286_e4f0,
    ),
    (
        include_bytes!("../../assets/test/gray1.png"),
        19,
        9,
        0x46ba_90f9,
    ),
    (
        include_bytes!("../../assets/test/gray16.png"),
        5,
        6,
        0x0be1_eee6,
    ),
    (
        include_bytes!("../../assets/test/palette4.png"),
        13,
        10,
        0xb9b3_f06a,
    ),
    (
        include_bytes!("../../assets/test/gray-alpha.png"),
        9,
        9,
        0x7822_a79b,
    ),
    (
        include_bytes!("../../assets/test/rgb.png"),
        10,
        12,
        0xf563_585c,
    ),
    (
        include_bytes!("../../assets/test/rgba16.png"),
        7,
        5,
        0x7b4b_f035,
    ),
    (
        include_bytes!("../../assets/logo.png"),
        1000,
        362,
        0x0209_fe54,
    ),
];

/// Reads pictures of several kinds, and damaged ones.
pub fn self_test(workspace: &mut Workspace) {
    for (file, width, height, expected) in TEST_PICTURES {
        let picture = Picture::new(file).expect("it is a picture");
        assert_eq!((picture.width, picture.height), (width, height));
        let mut sum = Checksum::new();
        let result = picture.read(workspace, |row| sum = sum.add(row.as_flattened()));
        assert_eq!((result, sum.finish()), (Ok(()), expected));
    }

    let (file, ..) = TEST_PICTURES[0];
    assert!(Picture::new(b"").is_err());
    assert!((0..file.len()).all(|length| Picture::new(&file[..length]).is_err()));
    let mut damaged = [0; 1024];
    let damaged = &mut damaged[..file.len()];
    for place in 0..file.len() {
        damaged.copy_from_slice(file);
        damaged[place] ^= 0x10;
        assert!(Picture::new(damaged).is_err(), "damage at {place}");
    }
}

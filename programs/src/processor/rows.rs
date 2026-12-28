//! Mixing whole rows of pixels, four at once.
//!
//! A pixel is `0x00RRGGBB`, and what comes out has nothing in its top byte. Amounts
//! are 0..=256, where 256 means that nothing of the old pixel is left.

use core::arch::asm;

/// How the sum of two parts becomes a whole number again.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    Down,
    Nearest,
}

impl Rounding {
    fn half(self) -> u32 {
        match self {
            Self::Down => 0,
            Self::Nearest => 128,
        }
    }
}

fn mix(old: u32, new: u32, amount: u32, half: u32) -> u32 {
    let rest = 256 - amount;
    let half_twice = half | half << 16;
    let outer = (old & 0x00FF_00FF) * rest + (new & 0x00FF_00FF) * amount + half_twice;
    let green = (old >> 8 & 0xFF) * rest + (new >> 8 & 0xFF) * amount + half;
    outer >> 8 & 0x00FF_00FF | green & 0x0000_FF00
}

/// Mixes one color into all pixels.
pub fn mix_color(row: &mut [u32], color: u32, amount: u32, rounding: Rounding) {
    let amount = amount.min(256);
    let color = color & 0x00FF_FFFF;
    if amount == 256 {
        row.fill(color);
        return;
    }
    let half = rounding.half();
    let (fours, last) = row.as_chunks_mut::<4>();
    if !fours.is_empty() {
        // SAFETY: this only changes the pixels in `fours`.
        unsafe {
            asm!(
                "pxor xmm7, xmm7",
                "movd xmm4, {color:e}",
                "punpcklbw xmm4, xmm7",
                "punpcklqdq xmm4, xmm4",
                "movd xmm5, {amount:e}",
                "pshuflw xmm5, xmm5, 0",
                "punpcklqdq xmm5, xmm5",
                "pmullw xmm4, xmm5",
                "movd xmm6, {half:e}",
                "pshuflw xmm6, xmm6, 0",
                "punpcklqdq xmm6, xmm6",
                "paddw xmm4, xmm6",
                "movd xmm5, {rest:e}",
                "pshuflw xmm5, xmm5, 0",
                "punpcklqdq xmm5, xmm5",
                "2:",
                "movdqu xmm0, [{at}]",
                "movdqa xmm1, xmm0",
                "punpcklbw xmm0, xmm7",
                "punpckhbw xmm1, xmm7",
                "pmullw xmm0, xmm5",
                "pmullw xmm1, xmm5",
                "paddw xmm0, xmm4",
                "paddw xmm1, xmm4",
                "psrlw xmm0, 8",
                "psrlw xmm1, 8",
                "packuswb xmm0, xmm1",
                // The top bytes go away.
                "pslld xmm0, 8",
                "psrld xmm0, 8",
                "movdqu [{at}], xmm0",
                "add {at}, 16",
                "dec {count}",
                "jnz 2b",
                color = in(reg) color,
                amount = in(reg) amount,
                rest = in(reg) 256 - amount,
                half = in(reg) half,
                at = inout(reg) fours.as_mut_ptr() => _,
                count = inout(reg) fours.len() => _,
                out("xmm0") _, out("xmm1") _, out("xmm4") _,
                out("xmm5") _, out("xmm6") _, out("xmm7") _,
                options(nostack),
            );
        }
    }
    for pixel in last {
        *pixel = mix(*pixel, color, amount, half);
    }
}

/// Mixes other pixels into a row, the same amount of all of them.
pub fn mix_row(row: &mut [u32], from: &[u32], amount: u32, rounding: Rounding) {
    let amount = amount.min(256);
    let half = rounding.half();
    let length = row.len().min(from.len());
    let (fours, last) = row[..length].as_chunks_mut::<4>();
    let (from_fours, from_last) = from[..length].as_chunks::<4>();
    if !fours.is_empty() {
        // SAFETY: this only reads `from_fours` and changes `fours`, which are equally
        // long.
        unsafe {
            asm!(
                "pxor xmm7, xmm7",
                "movd xmm4, {amount:e}",
                "pshuflw xmm4, xmm4, 0",
                "punpcklqdq xmm4, xmm4",
                "movd xmm5, {rest:e}",
                "pshuflw xmm5, xmm5, 0",
                "punpcklqdq xmm5, xmm5",
                "movd xmm6, {half:e}",
                "pshuflw xmm6, xmm6, 0",
                "punpcklqdq xmm6, xmm6",
                "2:",
                "movdqu xmm0, [{at}]",
                "movdqu xmm2, [{from}]",
                "movdqa xmm1, xmm0",
                "movdqa xmm3, xmm2",
                "punpcklbw xmm0, xmm7",
                "punpckhbw xmm1, xmm7",
                "punpcklbw xmm2, xmm7",
                "punpckhbw xmm3, xmm7",
                "pmullw xmm0, xmm5",
                "pmullw xmm1, xmm5",
                "pmullw xmm2, xmm4",
                "pmullw xmm3, xmm4",
                "paddw xmm0, xmm2",
                "paddw xmm1, xmm3",
                "paddw xmm0, xmm6",
                "paddw xmm1, xmm6",
                "psrlw xmm0, 8",
                "psrlw xmm1, 8",
                "packuswb xmm0, xmm1",
                "pslld xmm0, 8",
                "psrld xmm0, 8",
                "movdqu [{at}], xmm0",
                "add {at}, 16",
                "add {from}, 16",
                "dec {count}",
                "jnz 2b",
                amount = in(reg) amount,
                rest = in(reg) 256 - amount,
                half = in(reg) half,
                at = inout(reg) fours.as_mut_ptr() => _,
                from = inout(reg) from_fours.as_ptr() => _,
                count = inout(reg) fours.len() => _,
                out("xmm0") _, out("xmm1") _, out("xmm2") _, out("xmm3") _,
                out("xmm4") _, out("xmm5") _, out("xmm6") _, out("xmm7") _,
                options(nostack),
            );
        }
    }
    for (pixel, &new) in last.iter_mut().zip(from_last) {
        *pixel = mix(*pixel, new, amount, half);
    }
}

/// Mixes pixels into a row whose top byte says how much there is of each, from 0
/// for nothing to 255 for all.
pub fn mix_own_shares(row: &mut [u32], from: &[u32]) {
    let length = row.len().min(from.len());
    let (fours, last) = row[..length].as_chunks_mut::<4>();
    let (from_fours, from_last) = from[..length].as_chunks::<4>();
    if !fours.is_empty() {
        // SAFETY: as in `mix_row`.
        unsafe {
            asm!(
                "pxor xmm7, xmm7",
                "movd xmm6, {whole:e}",
                "pshuflw xmm6, xmm6, 0",
                "punpcklqdq xmm6, xmm6",
                "2:",
                "movdqu xmm2, [{from}]",
                "movdqu xmm0, [{at}]",
                "movdqa xmm4, xmm2",
                "psrld xmm4, 24",
                // From 0..=255 to 0..=256.
                "movdqa xmm5, xmm4",
                "psrld xmm5, 7",
                "paddd xmm4, xmm5",
                // The same amount for all colors of a pixel.
                "packssdw xmm4, xmm4",
                "punpcklwd xmm4, xmm4",
                "movdqa xmm5, xmm4",
                "punpckldq xmm4, xmm4",
                "punpckhdq xmm5, xmm5",
                "movdqa xmm1, xmm0",
                "movdqa xmm3, xmm2",
                "punpcklbw xmm0, xmm7",
                "punpckhbw xmm1, xmm7",
                "punpcklbw xmm2, xmm7",
                "punpckhbw xmm3, xmm7",
                "pmullw xmm2, xmm4",
                "pmullw xmm3, xmm5",
                "movdqa xmm8, xmm6",
                "movdqa xmm9, xmm6",
                "psubw xmm8, xmm4",
                "psubw xmm9, xmm5",
                "pmullw xmm0, xmm8",
                "pmullw xmm1, xmm9",
                "paddw xmm0, xmm2",
                "paddw xmm1, xmm3",
                "psrlw xmm0, 8",
                "psrlw xmm1, 8",
                "packuswb xmm0, xmm1",
                "pslld xmm0, 8",
                "psrld xmm0, 8",
                "movdqu [{at}], xmm0",
                "add {at}, 16",
                "add {from}, 16",
                "dec {count}",
                "jnz 2b",
                whole = in(reg) 256,
                at = inout(reg) fours.as_mut_ptr() => _,
                from = inout(reg) from_fours.as_ptr() => _,
                count = inout(reg) fours.len() => _,
                out("xmm0") _, out("xmm1") _, out("xmm2") _, out("xmm3") _, out("xmm4") _,
                out("xmm5") _, out("xmm6") _, out("xmm7") _, out("xmm8") _, out("xmm9") _,
                options(nostack),
            );
        }
    }
    for (pixel, &new) in last.iter_mut().zip(from_last) {
        let share = new >> 24;
        *pixel = mix(*pixel, new, share + (share >> 7), 0);
    }
}

/// Mixes a color into a row through a mask, which says how much each pixel gets: 0
/// for nothing, and 255 for all. `amount` makes all of it weaker.
pub fn mix_mask(row: &mut [u32], mask: &[u8], color: u32, amount: u32) {
    let color = color & 0x00FF_FFFF;
    let amount = amount.min(256);
    let length = row.len().min(mask.len());
    let (fours, last) = row[..length].as_chunks_mut::<4>();
    let (mask_fours, mask_last) = mask[..length].as_chunks::<4>();
    if !fours.is_empty() {
        // With 256, the product of two amounts would not fit. That is only so if
        // nothing gets weaker, and then the shift by 8 does not happen either.
        let (factor, shift) = if amount == 256 { (1, 0) } else { (amount, 8) };
        // SAFETY: as in `mix_row`, with bytes instead of pixels on one side.
        unsafe {
            asm!(
                "pxor xmm7, xmm7",
                "movd xmm3, {color:e}",
                "punpcklbw xmm3, xmm7",
                "punpcklqdq xmm3, xmm3",
                "movd xmm6, {whole:e}",
                "pshuflw xmm6, xmm6, 0",
                "punpcklqdq xmm6, xmm6",
                "movd xmm8, {full:e}",
                "pshuflw xmm8, xmm8, 0",
                "movd xmm9, {factor:e}",
                "pshuflw xmm9, xmm9, 0",
                "movd xmm10, {shift:e}",
                "2:",
                "mov {four:e}, [{mask}]",
                "test {four:e}, {four:e}",
                "jz 3f",
                "movd xmm4, {four:e}",
                "punpcklbw xmm4, xmm7",
                // 255 becomes 256.
                "movdqa xmm5, xmm4",
                "pcmpeqw xmm5, xmm8",
                "psubw xmm4, xmm5",
                "pmullw xmm4, xmm9",
                "psrlw xmm4, xmm10",
                "punpcklwd xmm4, xmm4",
                "movdqa xmm5, xmm4",
                "punpckldq xmm4, xmm4",
                "punpckhdq xmm5, xmm5",
                "movdqu xmm0, [{at}]",
                "movdqa xmm1, xmm0",
                "punpcklbw xmm0, xmm7",
                "punpckhbw xmm1, xmm7",
                "movdqa xmm11, xmm6",
                "movdqa xmm12, xmm6",
                "psubw xmm11, xmm4",
                "psubw xmm12, xmm5",
                "pmullw xmm0, xmm11",
                "pmullw xmm1, xmm12",
                "pmullw xmm4, xmm3",
                "pmullw xmm5, xmm3",
                "paddw xmm0, xmm4",
                "paddw xmm1, xmm5",
                "psrlw xmm0, 8",
                "psrlw xmm1, 8",
                "packuswb xmm0, xmm1",
                "pslld xmm0, 8",
                "psrld xmm0, 8",
                "movdqu [{at}], xmm0",
                "3:",
                "add {at}, 16",
                "add {mask}, 4",
                "dec {count}",
                "jnz 2b",
                color = in(reg) color,
                whole = in(reg) 256,
                full = in(reg) 255,
                factor = in(reg) factor,
                shift = in(reg) shift,
                four = out(reg) _,
                at = inout(reg) fours.as_mut_ptr() => _,
                mask = inout(reg) mask_fours.as_ptr() => _,
                count = inout(reg) fours.len() => _,
                out("xmm0") _, out("xmm1") _, out("xmm3") _, out("xmm4") _, out("xmm5") _,
                out("xmm6") _, out("xmm7") _, out("xmm8") _, out("xmm9") _, out("xmm10") _,
                out("xmm11") _, out("xmm12") _,
                options(nostack),
            );
        }
    }
    for (pixel, &share) in last.iter_mut().zip(mask_last) {
        if share > 0 {
            let share = u32::from(share) + u32::from(share == 255);
            *pixel = mix(*pixel, color, (share * amount) >> 8, 0);
        }
    }
}

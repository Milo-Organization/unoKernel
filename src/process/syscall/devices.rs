//! Calls for the screen, the mouse and sound.

use super::{read_fields, read_memory, terminal, until};
use crate::abi::{Error, Mouse, Picture};
use crate::cpu::processors;
use crate::{console::log, drivers::sound, input::mouse, process::task};

pub(super) fn draw(address: u64) -> Result<u64, Error> {
    const FIELDS: usize = size_of::<Picture>() / 8;
    const { assert!(size_of::<Picture>() == 32) };

    if terminal().is_some() || !task::has_focus() {
        return Err(Error::AlreadyInUse);
    }
    let [pixels, first, second, third] = read_fields::<FIELDS>(address)?;
    let halves = |field: u64| [field as u32 as usize, (field >> 32) as usize];
    let ([stride, width], [height, x], [y, _]) = (halves(first), halves(second), halves(third));
    if !pixels.is_multiple_of(4) || width > stride {
        return Err(Error::BadArgument);
    }
    let (screen_width, screen_height) = mouse::screen_size();
    let width = width.min(usize::from(screen_width).saturating_sub(x));
    let height = height.min(usize::from(screen_height).saturating_sub(y));
    let me = task::current_id();
    let mut buffer = [0u32; 1024];
    for row in 0..height {
        let start = (row * stride) as u64 * 4;
        let start = pixels.checked_add(start).ok_or(Error::BadAddress)?;
        for done in (0..width).step_by(buffer.len()) {
            let part = &mut buffer[..(width - done).min(1024)];
            // SAFETY: every number is a valid pixel, and these are as many bytes.
            let bytes = unsafe {
                core::slice::from_raw_parts_mut(part.as_mut_ptr().cast::<u8>(), part.len() * 4)
            };
            let from = start.checked_add(done as u64 * 4);
            read_memory(from.ok_or(Error::BadAddress)?, bytes)?;
            if !log::draw_row(me, x + done, y + row, part) {
                return Err(Error::NoDevice);
            }
        }
        // Large pictures take a while, and nobody has to wait for all of it.
        if row % 16 == 15 {
            processors::share_kernel();
        }
    }
    crate::cpu::flush_writes();
    Ok(0)
}

pub(super) fn play(address: u64, count: u64) -> Result<u64, Error> {
    const SIZE: u64 = size_of::<sound::Sample>() as u64;

    let size = count.checked_mul(SIZE).ok_or(Error::BadArgument)?;
    address.checked_add(size).ok_or(Error::BadAddress)?;
    let mut data = [0; 512 * SIZE as usize];
    let mut samples = [[0; 2]; 512];
    let mut done = 0;
    while done < size {
        let part = &mut data[..(size - done).min(512 * SIZE) as usize];
        read_memory(address + done, part)?;
        let sides = part
            .as_chunks()
            .0
            .iter()
            .map(|&side| i16::from_le_bytes(side));
        samples
            .as_flattened_mut()
            .iter_mut()
            .zip(sides)
            .for_each(|(to, from)| *to = from);
        sound::play(&samples[..part.len() / SIZE as usize])?;
        done += part.len() as u64;
    }
    sound::waiting()
}

pub(super) fn mouse_code(state: mouse::State) -> u64 {
    let mouse::State {
        x,
        y,
        buttons,
        wheel,
        presses,
    } = state;
    Mouse {
        x,
        y,
        buttons,
        wheel,
        presses,
    }
    .to_code()
}

pub(super) fn read_mouse(known: u64, timeout: u64) -> Result<u64, Error> {
    // Like the keyboard, it belongs to one program at a time.
    let has_changed = || task::has_focus() && mouse_code(mouse::state()) != known;
    if task::wait_for(until(timeout), has_changed) {
        let known = Mouse::from_code(known);
        Ok(mouse_code(mouse::after(mouse::State {
            x: known.x,
            y: known.y,
            buttons: known.buttons,
            wheel: known.wheel,
            presses: known.presses,
        })))
    } else {
        Err(Error::TimedOut)
    }
}

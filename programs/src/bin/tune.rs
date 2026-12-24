//! Plays a tune. The argument can have one of your own, with the letters of the
//! notes, spaces for pauses, and a number for how long to hold a note.

#![no_std]
#![no_main]

use uno::sound::{self, RATE, Sample};
use uno::{Error, println};

uno::program!(main);

/// A folk song from the 18th century.
const TUNE: &str = "ccggaag2ffeeddc2";

fn main(argument: &str) {
    let tune = if argument.is_empty() { TUNE } else { argument };
    let mut notes = tune.chars().peekable();
    while let Some(note) = notes.next() {
        let length = notes.next_if(char::is_ascii_digit);
        let length = length.and_then(|length| length.to_digit(10)).unwrap_or(1);
        if let Err(error) = play(frequency(note), length) {
            println!("cannot play sound: {error}");
            uno::exit(1);
        }
    }
    // The last note is still on its way.
    uno::sleep(800);
}

/// In hertz, or zero for a pause.
fn frequency(note: char) -> u32 {
    match note.to_ascii_lowercase() {
        'c' => 262,
        'd' => 294,
        'e' => 330,
        'f' => 349,
        'g' => 392,
        'a' => 440,
        'b' | 'h' => 494,
        _ => 0,
    }
}

fn play(frequency: u32, length: u32) -> Result<(), Error> {
    let count = RATE * 3 / 10 * length;
    let mut samples = [Sample::default(); 512];
    for start in (0..count).step_by(samples.len()) {
        for (place, sample) in (start..count).zip(&mut samples) {
            // Goes up and down in straight lines, and gets quieter.
            let wave = place * frequency % RATE * 4;
            let height = (wave as i32 - 2 * RATE as i32).abs() - RATE as i32;
            let loudness = (count - place).min(count / 2) * 256 / count;
            *sample = [(height / 8 * loudness as i32 / 128) as i16; 2];
        }
        sound::play(&samples[..(count - start).min(512) as usize])?;
    }
    Ok(())
}

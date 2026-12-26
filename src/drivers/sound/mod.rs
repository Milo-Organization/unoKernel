//! Sound. Everyone who plays something gets mixed together here, and the driver
//! only has to play the result.
//!
//! The mix is a ring in memory that the sound card reads all the time. New sound
//! goes in ahead of it, and what was played gets cleared behind it.

mod hda;

use crate::cpu::MAX_TASKS;
use crate::drivers::pci::{self, SharedPage};
use crate::memory::frames::FRAME_SIZE;
use crate::process::task;
use crate::util::sync::{SpinGuard, SpinLock};
use crate::util::text::Text;
use crate::{abi::Error, println};

/// How many times per second there is a new value for both speakers.
pub const RATE: usize = 48_000;
/// The values for the left and the right speaker.
pub type Sample = [i16; 2];

const PAGES: usize = 32;
const PAGE_SAMPLES: usize = FRAME_SIZE as usize / size_of::<Sample>();
/// How much fits into the ring, which is around two thirds of a second.
const LENGTH: u64 = (PAGES * PAGE_SAMPLES) as u64;
/// How far ahead of the card new sound starts.
const HEAD_START: u64 = 2048;
/// The card may read this far ahead of the position that it reports.
const DISTANCE: u64 = 1024;

pub const MAX_VOLUME: u8 = 100;

/// What a driver has to offer.
trait Driver {
    fn name(&self) -> Text;
    /// Plays the ring from the start, over and over.
    fn start(&mut self) -> Result<(), &'static str>;
    fn stop(&mut self);
    /// How far into the ring the card is, in bytes.
    fn position(&self) -> usize;
}

struct Output {
    card: hda::Card,
    ring: [SharedPage; PAGES],
    is_running: bool,
    /// How many samples were played since the start.
    played: u64,
    players: [Option<Player>; MAX_TASKS],
    volume: u8,
}

/// Someone who plays something.
#[derive(Clone, Copy)]
struct Player {
    task: u64,
    /// Where its next sample goes, counted like `played`.
    end: u64,
}

static OUTPUT: SpinLock<Option<Output>> = SpinLock::new(None);

/// The driver waits for its card while it has this lock, and other tasks can run
/// in that time, so just waiting for it would be forever.
fn lock_output() -> SpinGuard<'static, Option<Output>> {
    loop {
        if let Some(output) = OUTPUT.try_lock() {
            return output;
        }
        task::give_way();
    }
}

/// Finds a sound card.
///
/// # Safety
/// Must be called once, with tasks and the timer running.
pub unsafe fn init() {
    let mut problem = "there is no sound card for this kernel";
    for device in pci::devices().filter(|device| hda::KINDS.contains(&device.kind())) {
        // SAFETY: only this driver uses devices of these kinds.
        match unsafe { open(&device) } {
            Ok(output) => {
                println!("sound: {}", output.card.name());
                *lock_output() = Some(output);
                if task::add_kernel_task("sound", run).is_err() {
                    println!("sound: there are too many tasks");
                    *lock_output() = None;
                }
                return;
            }
            // Graphics cards have one too, for the screen's speakers.
            Err(reason) => problem = reason,
        }
    }
    println!("sound: none, {problem}");
}

/// # Safety
/// Nothing else may use the device.
unsafe fn open(device: &pci::Device) -> Result<Output, &'static str> {
    // SAFETY: the caller promises that the device is ours.
    let mut card = unsafe { hda::Card::open(device) }?;
    let mut ring = [const { None }; PAGES];
    for page in &mut ring {
        *page = Some(SharedPage::new(card.long_addresses())?);
    }
    let ring = ring.map(|page| page.expect("all of them were just filled"));
    // SAFETY: the pages stay for as long as the kernel runs.
    unsafe { card.set_ring(&ring) };
    Ok(Output {
        card,
        ring,
        is_running: false,
        played: 0,
        players: [None; MAX_TASKS],
        volume: 70,
    })
}

/// The task that keeps the ring clean.
extern "sysv64" fn run() -> ! {
    loop {
        let is_running = lock_output().as_mut().is_some_and(|output| {
            output.update();
            output.is_running
        });
        // Nothing has to happen while it is quiet.
        task::sleep(if is_running { 20 } else { 200 });
    }
}

impl Output {
    fn place(&self, sample: u64) -> (&SharedPage, usize) {
        let place = (sample % LENGTH) as usize;
        let page = &self.ring[place / PAGE_SAMPLES];
        (page, place % PAGE_SAMPLES * size_of::<Sample>())
    }

    /// Finds out how far the card is, and cleans up behind it.
    fn update(&mut self) {
        if !self.is_running {
            return;
        }
        let position = (self.card.position() / size_of::<Sample>()) as u64 % LENGTH;
        let step = (position + LENGTH - self.played % LENGTH) % LENGTH;
        for sample in self.played..self.played + step {
            let (page, offset) = self.place(sample);
            page.write(offset, [0i16; 2]);
        }
        self.played += step;
        let last = self.players.iter().flatten().map(|player| player.end).max();
        for player in &mut self.players {
            *player = player.filter(|player| player.end > self.played);
        }
        if last.is_none_or(|last| self.played > last + HEAD_START) {
            self.card.stop();
            self.is_running = false;
        }
    }

    /// Adds sound from a task to the mix. Returns how much of it there was room
    /// for.
    fn add(&mut self, task: u64, samples: &[Sample]) -> Result<usize, &'static str> {
        self.update();
        if !self.is_running {
            for page in &self.ring {
                page.clear();
            }
            self.played = 0;
            self.players = [None; MAX_TASKS];
            self.card.start()?;
            self.is_running = true;
        }
        let mut players = self.players.iter();
        let place = players.position(|p| p.is_some_and(|p| p.task == task));
        let Some(place) = place.or_else(|| self.players.iter().position(Option::is_none)) else {
            return Ok(0);
        };
        let earliest = self.played + HEAD_START;
        let start = self.players[place].map_or(earliest, |player| player.end.max(earliest));
        let room = (self.played + LENGTH - DISTANCE).saturating_sub(start);
        let count = samples.len().min(room as usize);
        for (i, sample) in samples[..count].iter().enumerate() {
            let (page, offset) = self.place(start + i as u64);
            let mixed: Sample = page.read(offset);
            page.write(offset, mix(mixed, *sample, self.volume));
        }
        let end = start + count as u64;
        self.players[place] = Some(Player { task, end });
        Ok(count)
    }
}

/// How many samples from this task are not played yet.
pub fn waiting() -> Result<u64, Error> {
    let task = task::current_thread_id();
    let mut output = lock_output();
    let output = output.as_mut().ok_or(Error::NoDevice)?;
    output.update();
    let mut players = output.players.iter().flatten();
    let own = players.find(|player| player.task == task && output.is_running);
    Ok(own.map_or(0, |player| player.end.saturating_sub(output.played)))
}

fn mix(mixed: Sample, new: Sample, volume: u8) -> Sample {
    core::array::from_fn(|side| {
        let new = i32::from(new[side]) * i32::from(volume) / i32::from(MAX_VOLUME);
        let sum = i32::from(mixed[side]) + new;
        sum.clamp(i16::MIN.into(), i16::MAX.into()) as i16
    })
}

/// Plays samples after everything else from the same thread. Waits until there was
/// room for all of them, which is a while before they can be heard.
pub fn play(samples: &[Sample]) -> Result<(), Error> {
    let task = task::current_thread_id();
    let mut rest = samples;
    while !rest.is_empty() {
        let count = {
            let mut output = lock_output();
            let output = output.as_mut().ok_or(Error::NoDevice)?;
            output.add(task, rest).map_err(|_| Error::DeviceFailed)?
        };
        rest = &rest[count..];
        if !rest.is_empty() {
            task::sleep(20);
        }
        if task::is_stopping() {
            return Err(Error::Stopping);
        }
    }
    Ok(())
}

pub fn volume() -> Option<u8> {
    lock_output().as_ref().map(|output| output.volume)
}

pub fn set_volume(volume: u8) -> Result<(), Error> {
    let mut output = lock_output();
    output.as_mut().ok_or(Error::NoDevice)?.volume = volume.min(MAX_VOLUME);
    Ok(())
}

/// The name of the sound card.
pub fn name() -> Option<Text> {
    lock_output().as_ref().map(|output| output.card.name())
}

/// One wave of a sine, for numbers from 0 to 65535. The result goes from -32767
/// to 32767, and is off by less than two percent of that.
fn sine(angle: u16) -> i32 {
    let half = i64::from(angle & 0x7FFF);
    // An approximation by Bhaskara, who found it around the year 600.
    let product = half * (0x8000 - half);
    let value = 32767 * 16 * product / (5 * 0x4000_0000 - 4 * product);
    if angle & 0x8000 == 0 {
        value as i32
    } else {
        -(value as i32)
    }
}

/// Plays a single tone.
pub fn beep(frequency: u32, milliseconds: u32) -> Result<(), Error> {
    const LOUDNESS: i32 = 10_000;
    /// Starting and ending slowly avoids a click.
    const FADE: usize = 480;

    let count = milliseconds as usize * RATE / 1000;
    let mut samples = [[0; 2]; 480];
    for start in (0..count).step_by(samples.len()) {
        let length = samples.len().min(count - start);
        for (i, sample) in samples[..length].iter_mut().enumerate() {
            let place = start + i;
            let angle = place as u64 * u64::from(frequency) * 65536 / RATE as u64;
            let fade = place.min(count - place).min(FADE) as i32;
            let value = sine(angle as u16) * LOUDNESS / 32767 * fade / FADE as i32;
            *sample = [value as i16; 2];
        }
        play(&samples[..length])?;
    }
    Ok(())
}

pub fn self_test() {
    assert_eq!(mix([5, -5], [100, 100], 50), [55, 45]);
    let loud = [i16::MAX, i16::MIN];
    assert_eq!(mix(loud, loud, 100), loud);
    assert_eq!([0, 0x4000, 0x8000, 0xC000].map(sine), [0, 32767, 0, -32767]);
    assert!((sine(0x1555) - 16384).abs() < 500);

    // The test script checks what this sounds like.
    let start = crate::cpu::timer::milliseconds();
    assert_eq!(beep(1000, 900), Ok(()));
    let is_quiet = || !lock_output().as_ref().expect("it is there").is_running;
    assert!(!is_quiet());
    assert!(task::poll_for(5000, is_quiet));
    let duration = crate::cpu::timer::milliseconds() - start;
    // The clock of the sound card is not quite the same.
    assert!((880..1300).contains(&duration), "{duration}");
}

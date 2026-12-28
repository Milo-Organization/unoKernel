//! How full the batteries were in the last day, for a picture of it.

use crate::abi::{POWER_SAMPLES, PowerInfo, PowerSample};
use crate::util::sync::SpinLock;

/// Between two samples, in milliseconds.
const PAUSE: u64 = PowerSample::MINUTES as u64 * 60_000;

struct History {
    samples: [PowerSample; POWER_SAMPLES],
    /// How many there have been. The place of the next one follows from that.
    count: usize,
    /// When the next one is due.
    next: u64,
}

static HISTORY: SpinLock<History> = SpinLock::new(History {
    samples: [PowerSample::EMPTY; POWER_SAMPLES],
    count: 0,
    next: 0,
});

impl History {
    fn add(&mut self, sample: PowerSample) {
        self.samples[self.count % POWER_SAMPLES] = sample;
        self.count += 1;
    }

    /// The oldest one has place zero.
    fn get(&self, place: usize) -> Option<PowerSample> {
        let first = self.count.saturating_sub(POWER_SAMPLES);
        let place = first.checked_add(place)?;
        (place < self.count).then(|| self.samples[place % POWER_SAMPLES])
    }
}

/// Keeps what a look has shown, if it is time for that.
pub fn follow(info: &PowerInfo, now: u64) {
    if !info.is(PowerInfo::HAS_BATTERY) {
        return;
    }
    let mut history = HISTORY.lock();
    if now >= history.next {
        history.next = now + PAUSE;
        history.add(PowerSample {
            percent: info.percent.min(100) as u8,
            is_plugged_in: info.is(PowerInfo::PLUGGED_IN).into(),
        });
    }
}

pub fn get(place: usize) -> Option<PowerSample> {
    HISTORY.lock().get(place)
}

pub fn self_test() {
    let mut history = HISTORY.lock();
    let before = history.count;
    let sample = |percent| PowerSample {
        percent,
        is_plugged_in: 0,
    };
    for number in 0..POWER_SAMPLES + 5 {
        history.add(sample((number % 100) as u8));
    }
    assert_eq!(history.get(0), Some(sample(5)));
    let last = (POWER_SAMPLES + 4) % 100;
    assert_eq!(history.get(POWER_SAMPLES - 1), Some(sample(last as u8)));
    assert_eq!(history.get(POWER_SAMPLES), None);
    assert_eq!(history.get(usize::MAX), None);
    history.count = before.min(1);
}

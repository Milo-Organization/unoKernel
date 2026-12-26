//! Movement like on springs.
//!
//! A spring pulls a value to its target, harder the further away it is, and
//! something slows it down. With little of that it swings past the target and
//! comes back, which is what makes things look alive.

/// The longest step that stays close to what a real spring does.
const STEP: u32 = 4;
/// After more steps than this, nobody can see how it got there.
const MOST_STEPS: u32 = 64;
/// Values and targets further out than this are not needed, and would not fit.
const FARTHEST: i32 = 1 << 24;
/// Slower than this, in 1/256 per second, and half a unit away, it is done.
const SLOW: i64 = 12 * 256;

/// A value that moves like it hangs on a spring. Whole numbers with 8 more bits
/// inside.
///
/// `value` is in whole numbers, so for small changes like a part from 0 to 1,
/// give it something like 0 and 4096.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spring {
    position: i64,
    /// Per second.
    speed: i64,
    target: i64,
    stiffness: i64,
    /// What slows it down, for each unit of speed, times 256.
    friction: i64,
}

impl Spring {
    /// It rests at `value`. A damping of 100 percent comes to the target as fast
    /// as it can without going past it, and less than that bounces.
    pub const fn new(value: i32, damping_percent: i32, stiffness: i32) -> Self {
        const fn within(number: i32, least: i32, most: i32) -> i64 {
            if number < least {
                least as i64
            } else if number > most {
                most as i64
            } else {
                number as i64
            }
        }
        let value = within(value, -FARTHEST, FARTHEST) * 256;
        let stiffness = within(stiffness, 1, 4000);
        // Without any damping it would never rest.
        let damping = within(damping_percent, 5, 200);
        Self {
            position: value,
            speed: 0,
            target: value,
            stiffness,
            friction: (stiffness as u64 * 65536).isqrt() as i64 * 2 * damping / 100,
        }
    }

    pub fn value(&self) -> i32 {
        ((self.position + 128) >> 8) as i32
    }

    pub fn target(&self) -> i32 {
        (self.target >> 8) as i32
    }

    /// How much the value changes in a second.
    pub fn speed(&self) -> i32 {
        (self.speed / 256) as i32
    }

    /// Goes there from where it is, and keeps its speed.
    pub fn go_to(&mut self, target: i32) {
        self.target = i64::from(target.clamp(-FARTHEST, FARTHEST)) * 256;
    }

    /// Is there at once, and rests.
    pub fn jump_to(&mut self, value: i32) {
        self.go_to(value);
        self.position = self.target;
        self.speed = 0;
    }

    fn rests(&self) -> bool {
        (self.position - self.target).abs() < 128 && self.speed.abs() < SLOW
    }

    /// How much the speed changes in a second.
    fn pull(&self, position: i64, speed: i64) -> i64 {
        -self.stiffness * (position - self.target) - self.friction * speed / 256
    }

    /// Lets some time pass. Returns whether it still moves.
    pub fn step(&mut self, milliseconds: u32) -> bool {
        if self.position == self.target && self.speed == 0 {
            return false;
        }
        let steps = milliseconds.div_ceil(STEP);
        if steps > MOST_STEPS {
            self.jump_to(self.target());
            return false;
        }
        for i in 0..steps {
            // In microseconds, and all of them add up to the whole time.
            let until =
                |count: u32| i64::from(milliseconds) * 1000 * i64::from(count) / i64::from(steps);
            let time = until(i + 1) - until(i);
            // First half of the step, to find out how things are in the middle
            // of it. That pull then counts for the whole step, which follows a
            // real spring much closer than one look at the start would.
            let middle = self.position + divide(self.speed.saturating_mul(time), 2_000_000);
            let middle_speed =
                self.speed + divide(self.pull(self.position, self.speed) * time, 2_000_000);
            self.speed += divide(self.pull(middle, middle_speed) * time, 1_000_000);
            self.position += divide(middle_speed.saturating_mul(time), 1_000_000);
            if self.rests() {
                self.position = self.target;
                self.speed = 0;
                return false;
            }
        }
        true
    }
}

/// Rounds to the closest number, so that small amounts do not get lost.
fn divide(number: i64, by: i64) -> i64 {
    (number + number.signum() * (by / 2)) / by
}

/// For fading: goes from 0 to 256, slowly at both ends.
pub fn ease(part: i32) -> i32 {
    let part = part.clamp(0, 256);
    (part * part * (3 * 256 - 2 * part)) >> 16
}

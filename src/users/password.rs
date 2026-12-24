//! Passwords. The device only keeps the result of a long calculation with each of
//! them, so nobody can read them, and trying many takes long.

use crate::abi::{Error, MAX_PASSWORD};
use crate::cpu::{processors, timer};
use crate::util::hash;
use crate::util::random;
use crate::util::sync::SpinLock;

const SIZE: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Password {
    /// How often the calculation repeats.
    pub rounds: u32,
    /// Random, so that the same password looks different for everyone.
    pub salt: [u8; 16],
    pub result: [u8; SIZE],
}

impl Password {
    /// About how long checking takes, in milliseconds. People do not notice, but
    /// someone who tries millions of passwords does.
    const TIME: u64 = 250;
    pub const FEWEST: u32 = 20_000;
    pub const MOST: u32 = 5_000_000;

    pub fn new(text: &str) -> Result<Self, Error> {
        if text.len() > MAX_PASSWORD || text.chars().any(char::is_control) {
            return Err(Error::BadArgument);
        }
        let mut salt = [0; 16];
        random::fill(&mut salt);
        // Find out what this device can do.
        let start = timer::microseconds();
        calculate(b"", &salt, Self::FEWEST / 4);
        let time = (timer::microseconds() - start).max(1);
        let rounds = u64::from(Self::FEWEST / 4) * Self::TIME * 1000 / time;
        let rounds = rounds.clamp(Self::FEWEST.into(), Self::MOST.into()) as u32;
        Ok(Self {
            rounds,
            salt,
            result: calculate(text.as_bytes(), &salt, rounds),
        })
    }

    fn is(&self, text: &str) -> bool {
        let result = calculate(text.as_bytes(), &self.salt, self.rounds);
        // Stopping at the first difference would tell where that is.
        let differences = result.iter().zip(&self.result);
        differences.fold(0, |all, (a, b)| all | (a ^ b)) == 0
    }
}

/// This is PBKDF2 with SHA-256, for a result as long as one checksum.
fn calculate(password: &[u8], salt: &[u8], rounds: u32) -> [u8; SIZE] {
    let key = hash::Key::new(password);
    let sign = |parts: &[&[u8]]| -> [u8; SIZE] {
        let code = key.sign(parts);
        code[..].try_into().expect("they have the same size")
    };
    let mut last = sign(&[salt, &1u32.to_be_bytes()]);
    let mut result = last;
    for round in 1..rounds {
        last = sign(&[&last]);
        result.iter_mut().zip(last).for_each(|(a, b)| *a ^= b);
        if round % 1024 == 0 {
            processors::share_kernel();
        }
    }
    result
}

/// Slows down whoever guesses.
struct Tries {
    wrong: u32,
    /// When the next one may come.
    next: u64,
}

static TRIES: SpinLock<Tries> = SpinLock::new(Tries { wrong: 0, next: 0 });

/// How long to wait after this many wrong ones, in milliseconds.
fn wait_after(wrong: u32) -> u64 {
    match wrong {
        0..=3 => 0,
        _ => 5_000 << (wrong - 4).min(4),
    }
}

/// Fails if this is not the password of an account. Without one, everything is
/// fine.
pub fn check(password: Option<&Password>, text: &str) -> Result<(), Error> {
    let Some(password) = password else {
        return Ok(());
    };
    {
        let mut tries = TRIES.lock();
        if timer::milliseconds() < tries.next {
            return Err(Error::TooManyTries);
        }
        // This counts before the answer is there, in case someone tries more than
        // one at a time.
        tries.wrong = tries.wrong.saturating_add(1);
        tries.next = timer::milliseconds() + wait_after(tries.wrong);
    }
    if text.len() > MAX_PASSWORD || !password.is(text) {
        return Err(Error::WrongPassword);
    }
    *TRIES.lock() = Tries { wrong: 0, next: 0 };
    Ok(())
}

pub fn self_test() {
    // From RFC 7914.
    let expected = [
        0x55, 0xac, 0x04, 0x6e, 0x56, 0xe3, 0x08, 0x9f, 0xec, 0x16, 0x91, 0xc2, 0x25, 0x44, 0xb6,
        0x05, 0xf9, 0x41, 0x85, 0x21, 0x6d, 0xde, 0x04, 0x65, 0xe6, 0x8b, 0x9d, 0x57, 0xc2, 0x0d,
        0xac, 0xbc,
    ];
    assert_eq!(calculate(b"passwd", b"salt", 1), expected);

    let password = Password::new("correct horse").expect("it is fine");
    assert!(password.rounds >= Password::FEWEST);
    assert!(password.is("correct horse"));
    assert!(!password.is("correct horsf") && !password.is(""));
    let again = Password::new("correct horse").expect("it is fine");
    assert_ne!(password.result, again.result);
    assert_eq!(Password::new("a\nb"), Err(Error::BadArgument));

    assert_eq!(check(None, "anything"), Ok(()));
    for _ in 0..4 {
        assert_eq!(check(Some(&password), "x"), Err(Error::WrongPassword));
    }
    // Now not even the right one works for a while.
    let right = || check(Some(&password), "correct horse");
    assert_eq!(right(), Err(Error::TooManyTries));
    TRIES.lock().next = 0;
    assert_eq!(right(), Ok(()));
    assert_eq!(check(Some(&password), "x"), Err(Error::WrongPassword));
    assert_eq!(right(), Ok(()));
    assert_eq!(
        [0, 3, 4, 5, 9, 99].map(wait_after),
        [0, 0, 5_000, 10_000, 80_000, 80_000]
    );
}

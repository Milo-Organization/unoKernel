//! Saving power: the processors get slower, and programs can see that they should do
//! less. Someone can turn it on, and it comes by itself when the battery gets low. The
//! choice is kept in a file on the unoKernel partition.

use crate::abi::{Error, PowerInfo, PowerSaver};
use crate::cpu::speed;
use crate::println;
use crate::process::task;
use crate::storage::unofs::{self, Path};
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const FILE: &str = "/power.txt";

/// What someone has chosen, as `PowerSaver::to_code` makes it.
static CHOICE: AtomicU64 = AtomicU64::new(PowerSaver::DEFAULT.to_code());
static IS_SAVING: AtomicBool = AtomicBool::new(false);

pub fn choice() -> PowerSaver {
    PowerSaver::from_code(CHOICE.load(Ordering::Relaxed)).unwrap_or(PowerSaver::DEFAULT)
}

pub fn is_saving() -> bool {
    IS_SAVING.load(Ordering::Relaxed)
}

/// Counts from now on, even if it cannot be saved.
pub fn choose(choice: PowerSaver) -> Result<(), Error> {
    CHOICE.store(choice.to_code(), Ordering::Relaxed);
    follow(&super::state());
    task::notify();
    let data = format(choice);
    let path = Path::TOP.join(FILE)?;
    unofs::replace(&path, data.len() as u64, &mut unofs::from_slice(&data))
}

/// Starts or ends it, if the battery or the choice says so.
pub fn follow(info: &PowerInfo) {
    let is_wanted = should_save(choice(), info);
    if IS_SAVING.swap(is_wanted, Ordering::Relaxed) != is_wanted {
        let what = if is_wanted { "saves" } else { "does not save" };
        println!("power: the device {what} power now");
        speed::set_slow(is_wanted);
    }
}

fn should_save(choice: PowerSaver, info: &PowerInfo) -> bool {
    let is_low = info.is(PowerInfo::DISCHARGING) && info.percent <= u32::from(choice.below);
    choice.is_on || (is_low && choice.below > 0)
}

/// A digit, a space, three digits and the end of the line.
fn format(choice: PowerSaver) -> [u8; 6] {
    let digit = |unit: u8| b'0' + choice.below / unit % 10;
    let is_on = b'0' + u8::from(choice.is_on);
    [is_on, b' ', digit(100), digit(10), digit(1), b'\n']
}

/// Someone can change the file, so what makes no sense counts as the usual choice.
fn parse(data: &[u8]) -> PowerSaver {
    let parse = || {
        let (is_on, below) = str::from_utf8(data).ok()?.trim().split_once(' ')?;
        let code = u64::from(is_on == "1") | below.parse::<u64>().ok()? << 8;
        PowerSaver::from_code(code)
    };
    parse().unwrap_or(PowerSaver::DEFAULT)
}

/// Reads the file. Needs unoFS.
pub fn init() {
    let mut buffer = [0; 16];
    let count = Path::TOP
        .join(FILE)
        .and_then(|path| unofs::read(&path, 0, &mut buffer))
        .unwrap_or(0);
    let choice = parse(&buffer[..count.min(16)]);
    CHOICE.store(choice.to_code(), Ordering::Relaxed);
}

pub fn self_test() {
    for is_on in [false, true] {
        for below in [0, 5, 20, 100] {
            let choice = PowerSaver { is_on, below };
            assert_eq!(parse(&format(choice)), choice);
            assert_eq!(PowerSaver::from_code(choice.to_code()), Some(choice));
        }
    }
    for bad in ["", "1", "0 101", "0 -4", "0 a"] {
        assert_eq!(parse(bad.as_bytes()), PowerSaver::DEFAULT);
    }
    let info = |state, percent| PowerInfo {
        state,
        percent,
        ..PowerInfo::default()
    };
    let choice = PowerSaver::DEFAULT;
    assert!(should_save(choice, &info(PowerInfo::DISCHARGING, 20)));
    assert!(!should_save(choice, &info(PowerInfo::DISCHARGING, 21)));
    assert!(!should_save(choice, &info(PowerInfo::CHARGING, 10)));
    let never = PowerSaver { below: 0, ..choice };
    assert!(!should_save(never, &info(PowerInfo::DISCHARGING, 0)));
    let always = PowerSaver {
        is_on: true,
        ..never
    };
    assert!(should_save(always, &info(0, 0)));
    speed::self_test();
}

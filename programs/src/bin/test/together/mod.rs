//! Threads, and programs that work together.

mod memory;
mod parallel;
mod show;
mod talk;
use memory::{test_protection, test_shared_memory, test_vectors};
pub use memory::{use_detached_memory, use_released_memory, use_shared};
pub use parallel::{crash_in_thread, exit_from_thread, overflow_in_thread, use_much_stack};
use parallel::{test_condition, test_ended, test_threads, test_use, test_waiting, use_while};
use show::{test_drawing, test_screen, test_windows};
pub use talk::echo;
use talk::{test_channels, test_sources, test_terminals};

use crate::try_call;
use alloc::vec::Vec;
use core::arch::asm;
use core::hint::black_box;
use core::sync::atomic::AtomicU64;
use uno::channels::{Channel, SharedMemory};
use uno::{Error, abi};

pub fn test() {
    test_threads();
    test_waiting();
    test_condition();
    test_vectors();
    test_protection();
    test_addresses();
    test_random();
    test_shared_memory();
    test_channels();
    test_terminals();
    test_sources();
    test_screen();
    test_system();
    test_drawing();
    test_windows();
}

fn test_system() {
    // Later than this was written, so moving it back cannot go below zero.
    let (shift, before) = (uno::system::clock_shift().unwrap(), uno::time().unwrap());
    let new = if shift > 0 { shift - 90 } else { shift + 90 };
    uno::system::set_clock_shift(new).unwrap();
    assert!(uno::system::clock_shift() == Ok(new));
    let moved = uno::time().unwrap() as i64 - before as i64;
    assert!((moved - i64::from(new - shift) * 60).abs() < 60);
    assert!(uno::system::set_clock_shift(9999) == Err(uno::Error::BadArgument));
    uno::system::set_clock_shift(shift).unwrap();

    let names: Vec<_> = uno::system::layouts().collect();
    assert!(names[0].as_str() == "English (US)");
    let layout = uno::system::layout().unwrap();
    uno::system::set_layout(names.len() - 1).unwrap();
    assert!(uno::system::layout() == Ok(names.len() - 1));
    assert!(uno::system::set_layout(names.len()) == Err(uno::Error::NotFound));
    uno::system::set_layout(layout).unwrap();
    layouts(&names);

    let tasks: Vec<_> = uno::system::tasks().collect();
    assert!(tasks.is_sorted_by(|a, b| a.id < b.id));
    let own = |task: &&uno::system::TaskInfo| task.name() == "test" && task.is_program == 1;
    // It is the only one that runs right now, and this is its only thread.
    let own: Vec<_> = tasks.iter().filter(own).collect();
    assert!(own.len() == 1 && own[0].threads == 1 && own[0].is_running == 1);
    test_use(own[0].id);
    test_ended();

    let mut place = 0;
    let mut was_found = false;
    while let Some(name) = uno::system::program_name(place, &mut [0; 64]) {
        was_found |= name == "test";
        place += 1;
    }
    assert!(was_found);
    assert_eq!(
        try_call(abi::TURN_OFF, [2, 0, 0, 0]),
        Err(Error::BadArgument)
    );

    // Either all of it is sent or nothing.
    let (one, two) = Channel::pair().expect("there is room");
    let data = [7; 4096];
    let mut count = 0;
    while one.send_now(&data).is_ok() {
        count += 1;
    }
    assert_eq!(one.send_now(&data), Err(Error::TimedOut));
    let mut buffer = alloc::vec![0; (count + 1) * 4096];
    two.receive_all(&mut buffer[..count * 4096])
        .expect("it is there");
    assert_eq!(two.receive(&mut buffer, 0), Err(Error::TimedOut));
    drop(two);
    assert_eq!(one.send_now(&data), Err(Error::Disconnected));

    use uno::calendar::Date;
    for (seconds, text, weekday) in [
        (0, "1970-01-01 00:00:00", "Thu"),
        (951_782_400, "2000-02-29 00:00:00", "Tue"),
        (1_798_761_599, "2026-12-31 23:59:59", "Thu"),
        (4_107_542_400, "2100-03-01 00:00:00", "Mon"),
    ] {
        let date = Date::from_seconds(seconds);
        assert_eq!(alloc::format!("{date}"), text);
        assert_eq!(date.weekday_name(), weekday);
    }
}

/// Addresses that got free are used again, but only where everything fits.
fn test_addresses() {
    let get = |pages| try_call(abi::ALLOCATE, [pages, 0, 0, 0]).expect("there is memory");
    let release = |address, pages| {
        assert_eq!(try_call(abi::RELEASE, [address, pages, 0, 0]), Ok(0));
    };
    let all = [get(3), get(3), get(3)];
    release(all[1], 3);
    let big = get(600);
    assert!(
        all.iter()
            .all(|&other| other + 3 * 4096 <= big || big + 600 * 4096 <= other)
    );
    let small = [get(1), get(1)];
    assert!(small.iter().all(|&address| address < big));
    release(all[0], 3);
    release(all[2], 3);
    release(big, 600);
    small.iter().for_each(|&address| release(address, 1));
}

fn test_random() {
    let mut all: Vec<u64> = (0..100).map(|_| uno::random_number()).collect();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 100);
    let mut buffer = alloc::vec![0; 5000];
    uno::fill_with_random(&mut buffer);
    let zeros = buffer.iter().filter(|&&byte| byte == 0).count();
    assert!(zeros < 60, "{zeros}");
}

fn number_at(memory: &SharedMemory, index: usize) -> &AtomicU64 {
    assert!((index + 1) * 8 <= memory.len());
    // SAFETY: the memory is there for as long as this is borrowed, and all
    // programs only use it like this.
    unsafe { &*memory.as_ptr().cast::<AtomicU64>().add(index) }
}

pub fn test_bad_arguments() {
    let unmapped = (1 << 46) + (1 << 36);
    let mut number = 0u64;
    let good = &raw mut number as u64;
    for address in [0, 0x10_0000, unmapped, 1 << 47, !7] {
        for (call, arguments) in [
            (abi::WAIT_ON, [address, 0, 0, 0]),
            (abi::WAKE, [address, 1, 0, 0]),
            (abi::RANDOM, [address, 8, 0, 0]),
            (abi::SHARE, [1, address, 0, 0]),
            (abi::ATTACH, [1, address, 0, 0]),
            (abi::DETACH, [address, 0, 0, 0]),
            (abi::OFFER, [address, 1, 0, 0]),
            (abi::JOIN, [address, 1, 0, 0]),
            (abi::START_IN, [address, 0, 0, 0]),
            (abi::WAIT_ANY, [address, 1, 0, 0]),
            (abi::DRAW, [address, 0, 0, 0]),
            (abi::NEXT_TASK, [0, address, 0, 0]),
            (abi::PROGRAM_NAME, [0, address, 64, 0]),
            (abi::JOIN_WIFI, [address, 1, 0, 0]),
            (abi::CHANGE_WIFI, [2, address, 1, 0]),
            (abi::PROTECT, [address & !0xFFF, 1, 1, 0]),
        ] {
            let result = try_call(call, arguments);
            assert_eq!(result, Err(Error::BadAddress), "{call} {address:#x}");
        }
    }
    for address in [0x10_0000, 1 << 47, 1 << 63] {
        for arguments in [[address, 0, 0, 0], [0, address, 0, 0], [0, 0, 0, address]] {
            let result = try_call(abi::START_THREAD, arguments);
            assert_eq!(result, Err(Error::BadAddress));
        }
        let result = try_call(abi::SET_THREAD_POINTER, [address, 0, 0, 0]);
        assert_eq!(result, Err(Error::BadAddress));
    }
    for (call, arguments) in [
        (abi::WAIT_ON, [good + 1, 0, 0, 0]),
        (abi::SHARE, [0, good, 0, 0]),
        (abi::SHARE, [u64::MAX, good, 0, 0]),
        (abi::WAIT_ANY, [good, 1 << 40, 0, 0]),
        (abi::STOP_IN, [999_999, 0, 0, 0]),
    ] {
        let result = try_call(call, arguments);
        assert_eq!(result, Err(Error::BadArgument), "{call}");
    }
    let result = try_call(abi::ATTACH, [12345, good, 0, 0]);
    assert_eq!(result, Err(Error::NotFound));
    let info = abi::StartInfo {
        name: ["test".as_ptr() as u64, 4],
        argument: [good, 0],
        terminal: 999_999,
    };
    let result = try_call(abi::START_IN, [&raw const info as u64, 0, 0, 0]);
    assert_eq!(result, Err(Error::BadArgument));

    // The segment leads to where the program wants it.
    let mut place = 0x1234_5678u64;
    let address = &raw mut place as u64;
    assert_eq!(try_call(abi::SET_THREAD_POINTER, [address, 0, 0, 0]), Ok(0));
    uno::sleep(20);
    let value: u64;
    // SAFETY: the segment starts at `place`.
    unsafe { asm!("mov {}, fs:[0]", out(reg) value) };
    assert_eq!(value, black_box(place));
}

/// Two keyboard layouts, and going from one to the other.
fn layouts(names: &[uno::system::LayoutName]) {
    use uno::system::{self, ChosenLayouts};
    let place = |wanted| names.iter().position(|name| name.as_str() == wanted);
    let (german, greek, russian) = (place("German"), place("Greek"), place("Russian"));
    let before = system::chosen_layouts().unwrap();
    let choose = |first: Option<usize>, second, is_several| {
        let first = first.unwrap();
        system::choose_layouts(first, second).unwrap();
        let chosen = ChosenLayouts {
            first,
            second,
            is_several,
        };
        assert!(system::chosen_layouts() == Ok(chosen));
    };
    choose(german, None, false);
    choose(german, russian, true);
    let short = system::short_layout_name(russian.unwrap());
    assert!(short.is_some_and(|name| name.as_str() == "ru"));
    system::use_layout(german).unwrap();
    system::use_layout(None).unwrap();
    assert!(system::layout().ok() == russian);
    assert!(system::use_layout(greek) == Err(uno::Error::NotFound));
    // The first of all is there for its Latin letters.
    choose(greek, russian, true);
    system::use_layout(None).unwrap();
    assert!(system::layout() == Ok(0));
    system::choose_layouts(before.first, before.second).unwrap();
}

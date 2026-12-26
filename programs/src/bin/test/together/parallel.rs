//! Threads, and waiting for them.

use crate::{overflow, try_call};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::arch::asm;
use core::hint::black_box;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use uno::sync::{Condition, Mutex, wait_on, wake};
use uno::{Error, FOREVER, abi, threads};

pub(super) fn test_threads() {
    const THREADS: u64 = 8;
    const ROUNDS: u64 = 5000;

    let sum = Arc::new(Mutex::new(0u64));
    let all: Vec<_> = (0..THREADS)
        .map(|number| {
            let sum = sum.clone();
            let action = move || {
                // All of them use the heap at once, too.
                let mut numbers = Vec::new();
                for round in 0..ROUNDS {
                    *sum.lock() += 1;
                    numbers.push(round * number);
                }
                numbers.into_iter().sum::<u64>()
            };
            threads::start(action).expect("there is room")
        })
        .collect();
    for (number, thread) in (0..).zip(all) {
        assert_eq!(thread.wait(), number * ROUNDS * (ROUNDS - 1) / 2);
    }
    assert_eq!(*sum.lock(), THREADS * ROUNDS);
    assert_eq!(Arc::strong_count(&sum), 1);

    // The memory of threads gets used again.
    let (_, before) = uno::memory();
    for number in 0..100u64 {
        let thread = threads::start(move || number).expect("there is room");
        assert_eq!(thread.wait(), number);
    }
    let (_, after) = uno::memory();
    assert!(before.saturating_sub(after) < 1 << 20);

    // Everything big adds and removes memory, while others use theirs.
    let all: Vec<_> = (1..5u8)
        .map(|number| {
            let action = move || {
                for size in (10_000..200_000).step_by(9001) {
                    let data = alloc::vec![number; size];
                    uno::sleep(0);
                    assert!(data.iter().all(|&byte| byte == number));
                }
            };
            threads::start(action).expect("there is room")
        })
        .collect();
    all.into_iter().for_each(threads::Thread::wait);
}

pub(super) fn test_waiting() {
    static NUMBER: AtomicU32 = AtomicU32::new(5);

    assert_eq!(wait_on(&NUMBER, 6, FOREVER), Ok(()));
    let before = uno::uptime();
    assert_eq!(wait_on(&NUMBER, 5, 30), Err(Error::TimedOut));
    assert!((30..200).contains(&(uno::uptime() - before)));
    wake(&NUMBER, 1);

    let thread = threads::start(|| {
        while NUMBER.load(Ordering::SeqCst) == 5 {
            let _ = wait_on(&NUMBER, 5, FOREVER);
        }
        NUMBER.load(Ordering::SeqCst)
    });
    let thread = thread.expect("there is room");
    uno::sleep(30);
    assert!(!thread.is_done());
    NUMBER.store(7, Ordering::SeqCst);
    wake(&NUMBER, 1);
    assert_eq!(thread.wait(), 7);
}

/// Two threads pass a number back and forth.
pub(super) fn test_condition() {
    static TURN: Mutex<u32> = Mutex::new(0);
    static CHANGED: Condition = Condition::new();

    fn play(remainder: u32) {
        loop {
            let mut turn = TURN.lock();
            while *turn % 2 != remainder && *turn < 200 {
                turn = CHANGED.wait(turn, FOREVER);
            }
            if *turn >= 200 {
                return;
            }
            *turn += 1;
            drop(turn);
            CHANGED.wake_all();
        }
    }
    let other = threads::start(|| play(1)).expect("there is room");
    play(0);
    other.wait();
    assert_eq!(*TURN.lock(), 200);
}

/// Uses a few MiB of stack. That is much more than a program starts with.
pub fn use_much_stack() -> u32 {
    #[inline(never)]
    fn go_down(depth: u64) -> u64 {
        let mut filler = black_box([depth; 512]);
        if depth > 0 {
            filler[0] += go_down(depth - 1);
        }
        filler[0]
    }
    assert_eq!(go_down(1000), 500_500);
    // The kernel can add some as well.
    let mut buffer = core::mem::MaybeUninit::<[u8; 100_000]>::uninit();
    let address = buffer.as_mut_ptr() as u64;
    assert_eq!(try_call(abi::RANDOM, [address, 100_000, 0, 0]), Ok(0));
    9
}

/// Ends the program while other threads run and wait.
pub fn exit_from_thread() {
    for _ in 0..3 {
        let _ = threads::start(|| uno::sleep(FOREVER));
        let _ = threads::start(|| {
            loop {
                core::hint::spin_loop();
            }
        });
    }
    let _ = threads::start(|| {
        uno::sleep(20);
        uno::exit(8);
    });
    uno::sleep(FOREVER);
}

pub fn crash_in_thread() {
    // SAFETY: not at all, which is the point.
    let _ = threads::start(|| unsafe { asm!("ud2") });
    uno::sleep(FOREVER);
}

pub fn overflow_in_thread() {
    let _ = threads::start(|| overflow(0));
    uno::sleep(FOREVER);
}

/// Uses memory in a thread, until `take_away` takes it away.
pub(super) fn use_while(address: u64, take_away: impl FnOnce()) {
    static IS_RUNNING: AtomicBool = AtomicBool::new(false);
    let _ = threads::start(move || {
        loop {
            // SAFETY: the kernel has to stop this.
            unsafe { (address as *mut u64).write_volatile(1) };
            IS_RUNNING.store(true, Ordering::Relaxed);
        }
    });
    while !IS_RUNNING.load(Ordering::Relaxed) {
        uno::sleep(1);
    }
    take_away();
    // It has to happen long before this.
    uno::sleep(2000);
}

/// Whoever ended is not there any more, even before anyone waits for that.
pub(super) fn test_ended() {
    let other = uno::Program::start("hello", "").unwrap();
    let is_there = || uno::system::tasks().any(|task| task.id == other.id());
    let start = uno::uptime();
    while is_there() {
        assert!(uno::uptime() < start + 10_000);
        uno::sleep(10);
    }
    assert!(other.wait().is_ok());
}

/// What the system says about the time and the memory that this program uses.
pub(super) fn test_use(id: u64) {
    let find = || uno::system::tasks().find(|task| task.id == id).unwrap();
    assert!((1..=256).contains(&uno::system::processors()));
    // Working counts, and sleeping does not. Others can take turns with it.
    let (first, start) = (find(), uno::uptime());
    while uno::uptime() < start + 100 {
        core::hint::spin_loop();
    }
    let second = find();
    uno::sleep(100);
    let third = find();
    let worked = second.used - first.used;
    let slept = third.used - second.used;
    assert!((20_000..250_000).contains(&worked), "worked {worked}");
    assert!(slept < 50_000, "slept {slept}");
    assert!(second.memory > 0 && second.user == u32::from(uno::users::who().user));

    // This has no destructor that could change the number in between.
    let pages = uno::allocate(16).unwrap();
    assert_eq!(find().memory, third.memory + 16 * 4096);
    let address = pages.as_ptr() as u64;
    try_call(abi::RELEASE, [address, 16, 0, 0]).unwrap();
    assert_eq!(find().memory, third.memory);
}

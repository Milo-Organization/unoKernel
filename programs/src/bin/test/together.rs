//! Threads, and programs that work together.

use crate::{overflow, start, try_call};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::arch::asm;
use core::hint::black_box;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use uno::channels::{Channel, Offer, SharedMemory};
use uno::screen::{self, Wait};
use uno::sync::{Condition, Mutex, wait_on, wake};
use uno::{Ending, Error, FOREVER, PAGE_SIZE, Program, abi, call, threads};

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

/// Draws at, around and far from every edge. Only what is inside may change.
fn test_drawing() {
    use uno::drawing::{Area, Canvas};
    use uno::widgets::{TextField, draw_button};

    const EDGE: u32 = 0xDEAD_BEEF;
    const FAR: i32 = i32::MAX;
    // The canvas only gets the middle of these.
    let mut pixels = alloc::vec![EDGE; 40 * 30 + 200];
    let mut other = [1u32; 20 * 20];
    for x in [-FAR, -50, -19, 0, 10, 39, 40, 41, 500, FAR - 40] {
        for y in [-FAR, -50, -19, 0, 10, 29, 30, 31, 500, FAR - 40] {
            for size in [0, 1, 20] {
                let mut canvas = Canvas::new(&mut pixels[100..1300], 40, 30);
                let area = Area::new(x, y, size, size);
                canvas.fill(area, 1);
                canvas.shade(area, 2, 100);
                canvas.fade(area, 3, 4);
                canvas.frame(area, 5);
                canvas.fill_round(area, 6, 6);
                canvas.copy(area, &other, 20);
                canvas.text(x, y, "ab\u{e9}", 7);
                canvas.text_in(area, "a long text", 8);
                draw_button(&mut canvas, area, "ok", true);
                TextField::new("some text").draw(&mut canvas, area);
            }
        }
    }
    assert!(
        pixels[..100]
            .iter()
            .chain(&pixels[1300..])
            .all(|&pixel| pixel == EDGE)
    );

    let mut canvas = Canvas::new(&mut other, 20, 20);
    canvas.clip = Area::new(5, 5, 2, 2);
    canvas.fill(Area::new(-3, -3, 100, 100), 9);
    assert_eq!(other.iter().filter(|&&pixel| pixel == 9).count(), 4);
}

/// Stands in for the desktop, which is another program.
fn test_windows() {
    use uno::color::Look;
    use uno::drawing::Area;
    use uno::windows::{self, CopiedText, Event, Request, Window};

    assert_eq!(Window::new("nobody", 10, 10).err(), Some(Error::NotFound));
    let offer = Offer::new(windows::NAME).expect("there is no desktop");
    let mut window = Window::new("a title", 100, 50).expect("there is one now");
    let channel = offer.accept(0).expect("it is waiting");
    let next = || {
        let mut bytes = [0; windows::REQUEST_SIZE];
        channel.receive_all(&mut bytes).expect("it is there");
        Request::from_bytes(&bytes).expect("this makes sense")
    };
    assert!(matches!(next(), Request::Title(title) if title.starts_with(b"a title\0")));
    let Request::Pixels {
        width: 100,
        height: 50,
        secret,
    } = next()
    else {
        panic!("this is no window");
    };
    let memory = SharedMemory::attach(secret).expect("it is shared");
    window.canvas().fill(Area::new(-5, 1, 6, 1), 0x0012_3456);
    window.show_all().expect("it is open");
    assert_eq!(next(), Request::Show(Area::new(0, 0, 100, 50)));
    // SAFETY: there are 5000 pixels, and nothing changes them now.
    let pixels = unsafe { core::slice::from_raw_parts(memory.as_ptr().cast::<u32>(), 5000) };
    let lit = pixels.iter().enumerate().filter(|&(_, &pixel)| pixel != 0);
    assert!(lit.eq([(100, &0x0012_3456)]));

    window.copy("some text").expect("there is memory");
    let Request::Copy { length, secret } = next() else {
        panic!("this is no text");
    };
    let mut buffer = [0; 20];
    let count = CopiedText::new(length, secret)
        .expect("it is shared")
        .read(&mut buffer);
    assert_eq!(&buffer[..count], b"some text");

    let key = screen::KeyEvent {
        code: 0x1E,
        is_pressed: true,
        held: screen::KeyEvent::SHIFT,
        character: 'A',
    };
    for event in [
        Event::Key(key),
        Event::Mouse {
            x: -4,
            y: 70_000,
            buttons: 5,
        },
        Event::Wheel(-3),
        Event::Resize {
            width: 640,
            height: 480,
        },
        Event::Focus(true),
        Event::Close,
        Event::Copied {
            length: 9,
            secret: u64::MAX - 1,
        },
        Event::Look(Look {
            seed: 0x70_97C8,
            is_dark: true,
        }),
    ] {
        channel.send_now(&event.to_bytes()).expect("there is room");
        assert_eq!(window.next_event(0), Ok(event));
    }
    drop(channel);
    assert_eq!(window.next_event(0), Err(Error::Disconnected));
    for (width, height) in [(0, 1), (1, 0), (windows::MAX_SIDE + 1, 1)] {
        assert_eq!(windows::pages_for(width, height), None);
    }
}

fn test_threads() {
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

fn test_waiting() {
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
fn test_condition() {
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

/// Checks that threads do not change each other's biggest registers, if the
/// processor has them.
fn test_vectors() {
    use core::arch::x86_64::__cpuid;
    const AVX_AND_KERNEL: u32 = 1 << 28 | 1 << 27;

    if __cpuid(1).ecx & AVX_AND_KERNEL != AVX_AND_KERNEL {
        return;
    }
    let all = [1u64, 2, 3, 4].map(|number| {
        threads::start(move || {
            for round in 0..20 {
                let value = [number, number << 20, !number, round];
                let mut result = [0u64; 4];
                // SAFETY: the processor and the kernel support these.
                unsafe {
                    asm!(
                        "vmovdqu ymm7, [{value}]",
                        "syscall", // others run in the meantime
                        "vmovdqu [{result}], ymm7",
                        "vzeroupper",
                        value = in(reg) &raw const value,
                        result = in(reg) &raw mut result,
                        inout("rax") abi::SLEEP => _,
                        in("rdi") 1,
                        out("rcx") _, out("r11") _, out("ymm7") _,
                    );
                }
                assert_eq!(result, value);
            }
        })
        .expect("there is room")
    });
    all.into_iter().for_each(threads::Thread::wait);
}

fn test_protection() {
    let page = uno::allocate(1).expect("there is memory");
    // Machine code for: return 42.
    page[..6].copy_from_slice(&[0xB8, 42, 0, 0, 0, 0xC3]);
    let address = page.as_mut_ptr() as u64;
    let protect = |address, pages, access| try_call(abi::PROTECT, [address, pages, access, 0]);
    assert_eq!(protect(address, 1, abi::access::RUN), Ok(0));
    // SAFETY: this is a whole function.
    let function: extern "C" fn() -> u32 = unsafe { core::mem::transmute(address) };
    assert_eq!(function(), 42);
    let result = try_call(abi::GET_FOLDER, [address, 100, 0, 0]);
    assert_eq!(result, Err(Error::BadAddress));
    assert_eq!(protect(address, 1, abi::access::NOTHING), Ok(0));
    let result = try_call(abi::WRITE, [address, 1, 0, 0]);
    assert_eq!(result, Err(Error::BadAddress));
    assert_eq!(protect(address, 1, abi::access::WRITE), Ok(0));
    assert_eq!(page[1], 42);
    page[1] = 43;

    assert_eq!(protect(address, 1, 4), Err(Error::BadArgument));
    assert_eq!(protect(address, 0, 1), Err(Error::BadArgument));
    assert_eq!(protect(address + 1, 1, 1), Err(Error::BadArgument));
    let code = test_protection as *const () as u64 & !0xFFF;
    assert_eq!(protect(code, 1, abi::access::WRITE), Err(Error::BadAddress));
    assert_eq!(try_call(abi::RELEASE, [address, 1, 0, 0]), Ok(0));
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

fn test_shared_memory() {
    let memory = SharedMemory::new(700).expect("there is memory");
    assert_eq!(memory.len(), 700 * PAGE_SIZE);
    let last = memory.len() / 8 - 1;
    assert_eq!(number_at(&memory, last).load(Ordering::Relaxed), 0);
    number_at(&memory, 0).store(123, Ordering::Relaxed);
    // Another program changes it, and wakes this one.
    let other = start(&alloc::format!("shared {}", memory.secret()));
    // SAFETY: this is the number that the other program changes.
    let signal = unsafe { &*memory.as_ptr().add(16).cast::<AtomicU32>() };
    while signal.load(Ordering::SeqCst) == 0 {
        assert_eq!(wait_on(signal, 0, 5000), Ok(()));
    }
    assert_eq!(number_at(&memory, 1).load(Ordering::Relaxed), 124);
    assert_eq!(number_at(&memory, last).load(Ordering::Relaxed), 5);
    assert_eq!(other.wait(), Ok(Ending::Exited(0)));

    // It can be there twice, and stays as long as one of them does.
    let again = SharedMemory::attach(memory.secret()).expect("it is there");
    assert_ne!(again.as_ptr(), memory.as_ptr());
    let secret = memory.secret();
    let address = memory.as_ptr() as u64;
    for call in [abi::RELEASE, abi::PROTECT] {
        let result = try_call(call, [address, 1, 0, 0]);
        assert_eq!(result, Err(Error::BadAddress));
    }
    drop(memory);
    assert_eq!(number_at(&again, 1).load(Ordering::Relaxed), 124);
    let result = try_call(abi::WRITE, [address, 1, 0, 0]);
    assert_eq!(result, Err(Error::BadAddress));
    drop(again);
    let result = SharedMemory::attach(secret).err();
    assert_eq!(result, Some(Error::NotFound));

    let (_, before) = uno::memory();
    for pages in [1, 511, 512, 513, 2000] {
        drop(SharedMemory::new(pages).expect("there is memory"));
    }
    let (_, after) = uno::memory();
    assert!(before.saturating_sub(after) < 1 << 20);
}

/// What the other program in `test_shared_memory` does.
pub fn use_shared(secret: &str) {
    let secret = secret.parse().expect("this is a number");
    let memory = SharedMemory::attach(secret).expect("it is there");
    let value = number_at(&memory, 0).load(Ordering::Relaxed);
    number_at(&memory, 1).store(value + 1, Ordering::Relaxed);
    number_at(&memory, memory.len() / 8 - 1).store(5, Ordering::Relaxed);
    uno::sleep(20);
    // SAFETY: as in `test_shared_memory`.
    let signal = unsafe { &*memory.as_ptr().add(16).cast::<AtomicU32>() };
    signal.store(1, Ordering::SeqCst);
    wake(signal, 1);
}

fn test_channels() {
    let (one, two) = Channel::pair().expect("there is room");
    one.send(b"hello").expect("it is open");
    let mut buffer = [0; 100];
    assert_eq!(two.receive(&mut buffer[..3], 0), Ok(3));
    assert_eq!(two.receive(&mut buffer[3..], 0), Ok(2));
    assert_eq!(&buffer[..5], b"hello");
    assert_eq!(two.receive(&mut buffer, 20), Err(Error::TimedOut));

    // Much more than there is room for.
    const SIZE: usize = 500_000;
    let sender = threads::start(move || {
        let data: Vec<u8> = (0..SIZE).map(|i| (i % 253) as u8).collect();
        two.send(&data).expect("it is open");
    });
    let mut data = alloc::vec![0; SIZE];
    one.receive_all(&mut data).expect("all of it arrives");
    assert!(
        data.iter()
            .enumerate()
            .all(|(i, &byte)| byte == (i % 253) as u8)
    );
    sender.expect("there is room").wait();
    assert_eq!(one.receive(&mut buffer, FOREVER), Ok(0));
    assert_eq!(one.send(b"nobody"), Err(Error::Disconnected));

    assert_eq!(Channel::join("test.offer"), Err(Error::NotFound));
    let offer = Offer::new("test.offer").expect("nobody has it");
    assert_eq!(Offer::new("test.offer"), Err(Error::AlreadyInUse));
    for name in ["", " a", "a\nb", "\u{e9}"] {
        assert_eq!(Offer::new(name), Err(Error::BadName), "{name:?}");
    }
    assert_eq!(offer.accept(0), Err(Error::TimedOut));
    let one = Channel::join("test.offer").expect("it is there");
    let other = Channel::join("test.offer").expect("it is there");
    one.send(b"first")
        .expect("this works before anyone accepts it");
    drop(other);
    let two = offer.accept(0).expect("one is waiting");
    assert_eq!(two.receive(&mut buffer, 0), Ok(5));
    // The other end is gone already, but there was one.
    let gone = offer.accept(0).expect("one is waiting");
    assert_eq!(gone.receive(&mut buffer, FOREVER), Ok(0));
    let waiting = Channel::join("test.offer").expect("it is there");
    drop(offer);
    assert_eq!(waiting.receive(&mut buffer, FOREVER), Ok(0));
    assert_eq!(Channel::join("test.offer"), Err(Error::NotFound));
}

/// A program that shows everything that someone types, in capital letters.
pub fn echo(takes_stop: bool) {
    if takes_stop {
        uno::take_stop(true);
        uno::print!("ok");
    }
    loop {
        let key = uno::read_key();
        if key == 'q' {
            uno::clear_screen();
            uno::print!("bye");
            uno::exit(3);
        }
        uno::print!("{}", key.to_uppercase());
    }
}

fn test_terminals() {
    let mut buffer = [0; 100];
    let (terminal, other) = Channel::pair().expect("there is room");
    let program = Program::start_in("test", "echo", other).expect("it can start");
    terminal.send("ab\u{e9}".as_bytes()).expect("it is open");
    terminal.receive_all(&mut buffer[..4]).expect("it answers");
    assert_eq!(&buffer[..4], "AB\u{c9}".as_bytes());
    terminal.send(b"q").expect("it is open");
    terminal.receive_all(&mut buffer[..4]).expect("it answers");
    assert_eq!(&buffer[..4], b"\x0Cbye");
    assert_eq!(terminal.receive(&mut buffer, 5000), Ok(0));
    assert_eq!(program.wait(), Ok(Ending::Exited(3)));

    let (terminal, other) = Channel::pair().expect("there is room");
    let program = Program::start_in("test", "echo", other).expect("it can start");
    terminal.stop_program().expect("it is running");
    assert_eq!(program.wait(), Ok(Ending::Stopped));
    assert!(terminal.stop_program().is_err());

    // One that handles Ctrl+C itself goes on.
    let (terminal, other) = Channel::pair().expect("there is room");
    let program = Program::start_in("test", "echo stop", other).expect("it can start");
    terminal
        .receive_all(&mut buffer[..2])
        .expect("it says that it is ready");
    assert_eq!(terminal.stop_program(), Err(Error::NotFound));
    terminal.send(b"\x03q").expect("it is open");
    terminal.receive_all(&mut buffer[..5]).expect("it answers");
    assert_eq!(&buffer[..5], b"\x03\x0Cbye");
    assert_eq!(program.wait(), Ok(Ending::Exited(3)));

    // A program without anyone at the other end does not wait forever.
    let (terminal, other) = Channel::pair().expect("there is room");
    drop(terminal);
    let program = Program::start_in("test", "say", other).expect("it can start");
    assert_eq!(program.wait(), Ok(Ending::Exited(0)));
    let (terminal, other) = Channel::pair().expect("there is room");
    drop(terminal);
    let program = Program::start_in("test", "echo", other).expect("it can start");
    assert_eq!(program.wait(), Ok(Ending::Exited(0)));
}

fn test_sources() {
    let (one, two) = Channel::pair().expect("there is room");
    let sleeper = start("sleep");
    let all = [Wait::nothing(), one.input(), sleeper.ended(), Wait::keys()];
    assert_eq!(Wait::any(&all, 20), Err(Error::TimedOut));
    assert_eq!(Wait::any(&[], 0), Err(Error::TimedOut));
    two.send(b"x").expect("it is open");
    assert_eq!(Wait::any(&all, FOREVER), Ok(1));
    assert_eq!(one.receive(&mut [0; 9], 0), Ok(1));
    sleeper.stop().expect("it is running");
    assert_eq!(Wait::any(&all, FOREVER), Ok(2));
    drop(two);
    assert_eq!(Wait::any(&all, FOREVER), Ok(1));
    assert_eq!(sleeper.wait(), Ok(Ending::Stopped));
    let known = uno::mouse::read_within(uno::mouse::Mouse::default(), 0);
    let known = known.expect("it is in the middle");
    assert_eq!(Wait::any(&[Wait::mouse(known)], 0), Err(Error::TimedOut));
    let result = Wait::any(&[Wait::mouse(uno::mouse::Mouse::default())], 0);
    assert_eq!(result, Ok(0));
}

fn test_screen() {
    let (width, height) = uno::screen_size();
    let pixels: Vec<u32> = (0..100 * 50u32).map(|i| i * 0x01_0305).collect();
    // The last ones are off the screen, partly or as a whole.
    let corner = (width - 10, height - 10);
    for place in [(0, 0), corner, (width, height), (u32::MAX, u32::MAX)] {
        assert_eq!(screen::draw(&pixels, 100, place, (100, 50)), Ok(()));
    }
    let result = screen::draw(&pixels, 100, (0, 0), (100, 51));
    assert_eq!(result, Err(Error::BadArgument));
    let result = screen::read_event_within(10);
    assert_eq!(result, Err(Error::TimedOut));
    uno::clear_screen();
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
fn use_while(address: u64, take_away: impl FnOnce()) {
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

pub fn use_released_memory() {
    let page = uno::allocate(1).expect("there is memory").as_ptr() as u64;
    // SAFETY: the thread should not get to use it any more.
    use_while(page, || unsafe {
        call(abi::RELEASE, [page, 1, 0, 0]).expect("it is ours");
    });
}

pub fn use_detached_memory() {
    let memory = SharedMemory::new(1).expect("there is memory");
    use_while(memory.as_ptr() as u64, || drop(memory));
}

/// Whoever ended is not there any more, even before anyone waits for that.
fn test_ended() {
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
fn test_use(id: u64) {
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

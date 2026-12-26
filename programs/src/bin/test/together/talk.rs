//! Channels and terminals.

use crate::start;
use alloc::vec::Vec;
use uno::channels::{Channel, Offer};
use uno::screen::Wait;
use uno::{Ending, Error, FOREVER, Program, threads};

pub(super) fn test_channels() {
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

pub(super) fn test_terminals() {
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

pub(super) fn test_sources() {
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

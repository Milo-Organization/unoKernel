//! Tries to get more than a user may have. The kernel starts this as a user, and
//! answers what it asks for, or as nobody.

use super::try_call;
use uno::abi::{self, account, rights};
use uno::users::{self, NOBODY};
use uno::{Ending, Error, Program, files, network, sound, system};

const REFUSED: Error = Error::NotAllowed;

fn is_refused<T>(result: Result<T, Error>) {
    assert_eq!(result.err(), Some(REFUSED));
}

/// All that is up to root, one way or another.
fn try_everything() {
    // The files of root and of the system.
    is_refused(files::read("/accounts.txt", 0, &mut [0; 8]));
    is_refused(files::read("/secret.txt", 0, &mut [0; 8]));
    for path in ["/accounts.txt", "/autostart.txt", "/clock.txt", "/new.txt"] {
        is_refused(files::write(path, b"mine"));
    }
    for path in ["/new", "/programs/new", "/users/new"] {
        is_refused(files::make_folder(path));
    }
    is_refused(files::remove("/accounts.txt"));
    is_refused(files::remove("/programs"));
    is_refused(files::move_to("/programs", "/old"));
    is_refused(files::move_to("/users/User", "/old"));
    is_refused(files::move_to("/clock.txt", "/users/User/clock.txt"));
    is_refused(files::read("/users/Third/x", 0, &mut []));
    is_refused(files::list("/users/Third").next().unwrap());
    for path in ["/", "/accounts.txt", "/programs", "/users"] {
        is_refused(users::set_rights(path, None, rights::SHARED));
        is_refused(users::set_rights(path, Some(1), rights::READ));
    }

    // Accounts, the device, and the calls that are for the guard.
    is_refused(users::add("Evil"));
    is_refused(users::set_password(0, ""));
    is_refused(users::rename(1, "Evil"));
    is_refused(users::remove(1));
    is_refused(users::set_device_name("evil"));
    is_refused(users::change_limits("test", 8, false));
    is_refused(try_call(abi::CHANGE_ACCOUNT, [account::ADD, 0, 0, 0]));
    is_refused(system::install(0, true));
    is_refused(users::guard::sign_in(1, ""));
    is_refused(users::guard::sign_out());
    is_refused(users::guard::answer(1, true, "secret"));
    assert_eq!(users::guard::question(), None);
    let wait = abi::Source {
        kind: abi::Source::QUESTION,
        value: 1,
    };
    let wait = &raw const wait as u64;
    is_refused(try_call(abi::WAIT_ANY, [wait, 1, 0, 0]));
}

/// Something without the screen cannot do anything to the whole device.
fn try_from_background() {
    let child = Program::start("test", "background").unwrap();
    // Waiting for it would give it the screen.
    let ended = uno::screen::Wait::any(&[child.ended()], 10_000);
    assert_eq!(ended, Ok(0));
    assert_eq!(child.wait(), Ok(Ending::Exited(0)));
}

pub fn in_background() {
    // If one of them works, nobody sees the end of the test.
    is_refused(try_call(abi::TURN_OFF, [1, 0, 0, 0]));
    is_refused(system::rest());
    if u64::from(users::who().user) == NOBODY {
        is_refused(system::set_layout(0));
        is_refused(system::choose_layouts(0, None));
        is_refused(system::use_layout(None));
        is_refused(system::set_clock_shift(5));
        is_refused(system::wifi::leave());
        is_refused(system::wifi::forget(b"x"));
        is_refused(uno::sound::set_volume(0));
    }
}

pub fn as_user() {
    let me = users::who();
    assert_eq!((me.user, me.has_root), (1, false));
    assert_eq!(users::home().as_str(), "/users/User");
    try_everything();
    is_refused(users::sudo("test that the answer is no"));
    assert!(!users::who().has_root);
    try_everything();
    try_from_background();

    // In its own folder, everything works.
    files::write("mine.txt", b"text").unwrap();
    let mine = users::rights_of("/users/User/mine.txt").unwrap();
    assert_eq!((mine.owner, mine.others), (1, rights::READ));
    is_refused(users::set_rights("mine.txt", Some(0), 0));
    is_refused(users::set_rights("mine.txt", Some(2), 0));
    users::set_rights("mine.txt", None, rights::PRIVATE).unwrap();
    assert_eq!(files::read("mine.txt", 0, &mut [0; 8]), Ok(4));
    for wrong in [3, 256, u64::MAX] {
        let path = "mine.txt";
        let arguments = [path.as_ptr() as u64, 8, abi::FOREVER, wrong];
        let result = try_call(abi::SET_RIGHTS, arguments);
        assert_eq!(result, Err(Error::BadArgument));
    }
    files::remove("mine.txt").unwrap();

    // Programs belong to the same user, and can be stopped.
    let child = Program::start("test", "sleep").unwrap();
    let who = users::who_has(child.id()).unwrap();
    assert_eq!((who.user, who.has_root), (1, false));
    child.stop().unwrap();
    assert_eq!(child.wait(), Ok(Ending::Stopped));
    assert_eq!(users::who_has(u64::MAX), Err(Error::NotFound));
}

pub fn as_nobody() {
    let me = users::who();
    assert_eq!((u64::from(me.user), me.has_root), (NOBODY, false));
    try_everything();
    try_from_background();
    is_refused(files::write("/users/User/x", b""));
    is_refused(files::read("/users/User/x", 0, &mut [0; 8]));
    is_refused(users::sudo("get in without a user"));
    is_refused(users::start_with_sudo("test", "root"));
}

pub fn with_sudo() {
    // The first password is wrong, but this program does not notice.
    users::sudo("test that the answer\nis yes").unwrap();
    let me = users::who();
    assert_eq!((me.user, me.has_root), (1, true));
    assert_eq!(files::read("/secret.txt", 0, &mut [0; 32]), Ok(9));
    // Asking again is not needed.
    users::sudo("").unwrap();
    // What it makes in the folder of the user belongs to the user.
    files::write("mine.txt", b"text").unwrap();
    assert_eq!(users::rights_of("mine.txt").unwrap().owner, 1);
    files::remove("mine.txt").unwrap();
    files::write("/new.txt", b"").unwrap();
    assert_eq!(users::rights_of("/new.txt").unwrap().owner, 0);
    files::remove("/new.txt").unwrap();
    // What it starts has root as well, but only the guard can sign people in.
    let child = Program::start("test", "root").unwrap();
    assert_eq!(child.wait(), Ok(Ending::Exited(0)));
    is_refused(users::guard::sign_in(1, ""));
}

pub fn start_with_sudo() {
    let child = users::start_with_sudo("test", "root").unwrap();
    assert_eq!(child.wait(), Ok(Ending::Exited(0)));
    // This one has nothing of that.
    assert!(!users::who().has_root);
    try_everything();
    let result = users::start_with_sudo("no such program", "");
    assert_eq!(result, Err(Error::NotFound));
}

/// The one that others start, to see whether it has root.
pub fn as_root() {
    assert!(users::who().has_root);
    assert_eq!(files::read("/secret.txt", 0, &mut [0; 32]), Ok(9));
}

pub fn ask_often() {
    // The kernel's test says no three times, and would notice a fourth question.
    for _ in 0..10 {
        is_refused(users::sudo("get on your nerves"));
    }
    is_refused(users::start_with_sudo("test", "root"));
    // Another program that it starts cannot ask for it either.
    let child = Program::start("test", "sudo-nobody").unwrap();
    assert_eq!(child.wait(), Ok(Ending::Exited(0)));
}

pub fn ask_nobody() {
    is_refused(users::sudo("ask when nobody is there"));
}

/// Works for a user, but someone has taken everything from it that they can.
pub fn as_limited() {
    assert_eq!(users::who().limits, users::limits::ALL);
    let address = core::net::Ipv4Addr::LOCALHOST;
    is_refused(network::ping(address, 10));
    is_refused(network::look_up("example.com"));
    is_refused(try_call(
        abi::CONNECT,
        [address.to_bits().into(), 80, 10, 0],
    ));
    is_refused(try_call(abi::LISTEN, [80, 0, 0, 0]));
    is_refused(try_call(abi::OPEN_PORT, [80, 0, 0, 0]));
    is_refused(system::wifi::join(b"x", ""));
    is_refused(system::wifi::leave());
    is_refused(sound::play(&[[0; 2]; 8]));
    is_refused(sound::set_volume(0));
    // The kernel's test would notice a question.
    is_refused(users::sudo("test that nobody gets asked"));
    is_refused(users::start_with_sudo("test", "root"));

    let path = "/Users/../users/User/mine.txt";
    is_refused(files::write(path, b"x"));
    is_refused(files::write("mine.txt", b"x"));
    is_refused(files::append(path, b"x"));
    is_refused(files::read(path, 0, &mut [0; 8]));
    is_refused(files::make_folder("new"));
    is_refused(files::remove(path));
    is_refused(files::move_to(path, "/users/User/other.txt"));
    is_refused(files::list("/users").next().unwrap());
    is_refused(files::list("/drives").next().unwrap());
    is_refused(users::rights_of(path));
    is_refused(users::set_rights(path, None, rights::SHARED));
    is_refused(Program::start("/users/User/tool", ""));
    // Everything else is as before.
    assert!(files::list("/programs").all(|entry| entry.is_ok()));
    is_refused(users::change_limits("test", 8, false));

    // Another program has no limits of its own, but gets these.
    let child = Program::start("hello", "").unwrap();
    assert_eq!(
        users::who_has(child.id()).unwrap().limits,
        users::limits::ALL
    );
    assert_eq!(child.wait(), Ok(Ending::Exited(0)));
}

/// Root still may do everything.
pub fn as_limited_root() {
    let me = users::who();
    assert_eq!((me.has_root, me.limits), (true, users::limits::ALL));
    files::write("mine.txt", b"x").unwrap();
    files::remove("mine.txt").unwrap();
}

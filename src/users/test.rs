//! Tests with programs that try to get more than they may have.

use super::{
    Error, Path, User, account, change, init, limits, needs_password, only_user, password, rights,
    saved, sudo, task, unofs,
};
use crate::abi::Ending;
use crate::process::program;

fn at(path: &str) -> Path {
    Path::TOP.join(path).expect("the path is fine")
}

fn put(path: &str, text: &str) {
    let data = &mut unofs::from_slice(text.as_bytes());
    assert_eq!(unofs::replace(&at(path), text.len() as u64, data), Ok(()));
}

fn owner(path: &str) -> Result<(User, u8), Error> {
    unofs::describe(&at(path)).map(|entry| (entry.owner, entry.rights))
}

/// A disk from before there were users.
fn test_first_start() {
    assert_eq!(unofs::format(), Ok(()));
    for folder in ["/programs", "/Downloads", "/Downloads/old"] {
        assert_eq!(unofs::make_folder(&at(folder)), Ok(()));
    }
    for file in ["/clock.txt", "/notes.txt", "/Downloads/old/photo.jpg"] {
        put(file, "x");
    }
    assert_eq!(init(), Ok(()));
    let first = Ok((User::FIRST, rights::READ));
    assert_eq!(owner("/users/User"), Ok((User::FIRST, rights::PRIVATE)));
    assert_eq!(owner("/users/User/notes.txt"), first);
    assert_eq!(owner("/users/User/Downloads/old/photo.jpg"), first);
    assert_eq!(owner("/notes.txt"), Err(Error::NotFound));
    for path in ["/clock.txt", "/programs", "/users"] {
        assert_eq!(owner(path), Ok((User::ROOT, rights::READ)));
    }
    assert_eq!(owner("/accounts.txt"), Ok((User::ROOT, rights::PRIVATE)));
    // Later files at the top stay there.
    put("/later.txt", "x");
    assert_eq!(init(), Ok(()));
    assert_eq!(owner("/later.txt"), Ok((User::ROOT, rights::READ)));
}

fn test_changes() {
    let change = |how, user: User, text| change(how, user.0.into(), text);
    assert_eq!(only_user(), Some(User::FIRST));
    assert_eq!(
        change(account::ADD, User::ROOT, "user"),
        Err(Error::AlreadyExists)
    );
    assert_eq!(change(account::ADD, User::ROOT, "a/b"), Err(Error::BadName));
    let other = change(account::ADD, User::ROOT, "Other").expect("there is room");
    assert_eq!((other, only_user()), (User(2), None));
    assert_eq!(owner("/users/Other"), Ok((other, rights::PRIVATE)));
    assert_eq!(
        change(account::RENAME, other, "USER"),
        Err(Error::AlreadyExists)
    );
    assert_eq!(change(account::RENAME, other, "Third"), Ok(other));
    assert_eq!(owner("/users/Third"), Ok((other, rights::PRIVATE)));
    assert_eq!(
        change(account::RENAME, User::ROOT, "me"),
        Err(Error::BadArgument)
    );
    assert_eq!(
        change(account::REMOVE, User::ROOT, ""),
        Err(Error::BadArgument)
    );
    assert_eq!(change(account::REMOVE, other, ""), Ok(other));
    assert_eq!(owner("/users/Third"), Ok((User::ROOT, rights::PRIVATE)));
    assert_eq!(change(account::REMOVE, other, ""), Err(Error::NotFound));
    // Whoever has the name later does not get the old folder.
    assert_eq!(
        change(account::ADD, User::ROOT, "third"),
        Err(Error::AlreadyExists)
    );
    assert_eq!(
        change(account::SET_PASSWORD, User::ROOT, "secret"),
        Ok(User::ROOT)
    );
    assert_eq!(needs_password(User::ROOT), Ok(true));
}

/// Runs the test program as a user, and answers what it asks for.
fn run(argument: &str, answers: &[(bool, &str, Result<(), Error>)]) -> Ending {
    let me = Some(task::current_id());
    let id = program::start("test", argument, me, None).expect("it can start");
    let mut answers = answers.iter();
    sudo::set_prompt(true);
    let ending = loop {
        let ending = task::wait_for_program_or(id, sudo::is_for_prompt);
        if let Some(ending) = ending.expect("it is running") {
            break ending;
        }
        let question = sudo::question().expect("it was there");
        assert_eq!((question.task, question.needs_password), (id, 1));
        let &(is_yes, password, result) = answers.next().expect("it asks too often");
        assert_eq!(
            sudo::answer(question.id + 1, true, ""),
            Err(Error::NotFound)
        );
        assert_eq!(sudo::answer(question.id, is_yes, password), result);
    };
    sudo::set_prompt(false);
    assert_eq!(answers.next(), None);
    ending
}

fn test_programs() {
    put("/secret.txt", "root only");
    assert_eq!(
        unofs::set_rights(&at("/secret.txt"), None, rights::PRIVATE),
        Ok(())
    );
    task::set_account(User::FIRST);
    task::set_folder(at("/users/User"));
    let fine = Ending::Exited(0);
    // It cannot do anything that is up to root, and gets nothing after a no.
    assert_eq!(run("user", &[(false, "", Ok(()))]), fine);
    // With the right password, it can, and so can what it starts.
    let wrong = (true, "guess", Err(Error::WrongPassword));
    assert_eq!(run("sudo", &[wrong, (true, "secret", Ok(()))]), fine);
    assert_eq!(run("sudo-start", &[(true, "secret", Ok(()))]), fine);
    // After too many times no, it does not even ask.
    assert_eq!(run("sudo-often", &[(false, "", Ok(())); 3]), fine);
    // With nobody there to ask, the answer is no.
    let me = Some(task::current_id());
    let id = program::start("test", "sudo-nobody", me, None).expect("it can start");
    assert_eq!(task::wait_for_program(id), Ok(fine));

    // Someone does not trust it.
    task::set_account(User::ROOT);
    assert_eq!(
        limits::change("test", crate::abi::limits::ALL, true),
        Ok(())
    );
    task::set_account(User::FIRST);
    assert_eq!(run("limited", &[]), fine);
    task::set_root(true);
    assert_eq!(run("limited-root", &[]), fine);
    assert_eq!(
        limits::change("test", crate::abi::limits::ALL, false),
        Ok(())
    );
    task::set_root(false);

    task::set_account(User::NOBODY);
    assert_eq!(run("nobody", &[]), fine);
    task::set_account(User::ROOT);
    task::set_folder(Path::TOP);
}

pub fn self_test() {
    password::self_test();
    sudo::self_test();
    test_first_start();
    saved::self_test();
    test_changes();
    limits::self_test();
    test_programs();
    assert_eq!(unofs::format(), Ok(()));
    // The programs in the other tests need this.
    assert_eq!(unofs::make_folder(&at("/tests")), Ok(()));
}

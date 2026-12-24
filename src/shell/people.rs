//! Users and sudo at the prompt. While no guard has the screen, this is where
//! people sign in, and where programs ask for root.

use super::{Line, System, execute};
use crate::abi::{Error, MAX_ACCOUNT_NAME, account};
use crate::process::task;
use crate::users::{self, User, guard, sudo};
use crate::{print, println};

/// Lets someone sign in, unless there is only one user and no password.
pub fn sign_in() {
    if let Some(user) = users::only_user()
        && users::sign_in(user, "").is_ok()
    {
        return;
    }
    let mut line = Line::new();
    loop {
        print!("user: ");
        line.read();
        let name = line.as_str().trim();
        if name.is_empty() {
            continue;
        }
        let user = users::find_name(name);
        // Whoever guesses does not get to know which names there are.
        let mut password = Line::secret();
        print!("password: ");
        password.read();
        let user = user.map_err(|error| match error {
            Error::NotFound => Error::WrongPassword,
            error => error,
        });
        match user.and_then(|user| users::sign_in(user, password.as_str())) {
            Ok(()) => return,
            Err(Error::BadArgument) => println!("root cannot sign in, try sudo as a user"),
            Err(Error::WrongPassword) => println!("the name or the password is wrong"),
            Err(error) => println!("{error}"),
        }
    }
}

pub fn change_user() {
    sign_out();
    sign_in();
}

pub fn sign_out() {
    if let Err(error) = users::sign_in(User::NOBODY, "") {
        println!("{error}");
    }
}

/// After the guard is gone, whoever sits here has to sign in again.
pub fn check_guard(id: u64) {
    if guard::end(id) {
        sign_out();
    }
}

/// Asks for root's password, if there is one.
fn has_password() -> bool {
    let mut password = Line::secret();
    if sudo::needs_password() {
        print!("password of root: ");
        password.read();
    }
    let result = sudo::check_password(password.as_str());
    if let Err(error) = result {
        println!("{error}");
    }
    result.is_ok()
}

/// Runs a command as root. The person has typed it here, so that is a yes.
pub fn run_as_root(system: &System, command: &str) {
    if command.is_empty() {
        println!("which command? for example \"sudo format\"");
        return;
    }
    if task::user() != User::ROOT && !has_password() {
        return;
    }
    let had_root = task::user() == User::ROOT;
    task::set_root(true);
    execute(system, command);
    task::set_root(had_root);
}

/// Lets the person decide whether a program gets root.
pub fn decide() {
    let Ok(question) = sudo::question() else {
        return;
    };
    let (program, text) = (question.program(), question.text());
    println!();
    if question.is_start != 0 {
        println!("sudo: run \"{program} {text}\" as root?");
    } else {
        println!("sudo: {program} wants to do everything as root");
        println!("      it says: {text}");
    }
    print!("yes or no: ");
    let mut line = Line::new();
    line.read();
    let is_yes = line.as_str().trim().eq_ignore_ascii_case("yes");
    if is_yes && !has_password() {
        // It can try again as long as the question is there.
        return;
    }
    let _ = sudo::decide(question.id, is_yes);
}

pub fn list_or_change(line: &str) {
    let (action, name) = line.split_once(' ').unwrap_or((line, ""));
    let name = name.trim();
    let find = || users::find_name(name).map(|user| u64::from(user.0));
    let result = match action {
        "" => return list(),
        "add" => users::change(account::ADD, 0, name),
        "remove" => find().and_then(|user| users::change(account::REMOVE, user, "")),
        "password" => find().and_then(|user| {
            // Asking first would be in vain.
            if task::user() != User::ROOT {
                return Err(Error::NotAllowed);
            }
            let mut lines = [Line::secret(), Line::secret()];
            for (line, text) in lines.iter_mut().zip(["new password", "again"]) {
                print!("{text}: ");
                line.read();
            }
            if lines[0].as_str() != lines[1].as_str() {
                return Err(Error::WrongPassword);
            }
            users::change(account::SET_PASSWORD, user, lines[0].as_str())
        }),
        _ => {
            println!("try \"users\", or \"sudo users add\", \"remove\" or \"password\" and a name");
            return;
        }
    };
    if let Err(error) = result {
        println!("{error}");
    }
}

fn list() {
    for place in 0.. {
        match users::describe(place) {
            Ok(info) => {
                let password = match info.has_password {
                    0 => "no password",
                    _ => "password",
                };
                let is_me = info.number == u32::from(task::account().0);
                let me = if is_me { ", signed in" } else { "" };
                println!("  {:<33}{password}{me}", info.name());
            }
            Err(Error::NotFound) => return,
            Err(error) => return println!("{error}"),
        }
    }
}

/// Shows or changes what the device is called.
pub fn name_device(name: &str) {
    if name.is_empty() {
        println!("{}", users::device_name(&mut [0; MAX_ACCOUNT_NAME]));
    } else if let Err(error) = users::set_device_name(name) {
        println!("{error}");
    }
}

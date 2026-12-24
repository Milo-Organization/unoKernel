//! Users, permissions and sudo in the terminal.

use super::split;
use alloc::string::String;
use uno::users::{self, Who, limits, rights};
use uno::{Ending, Error, print, println};

/// Runs a command as root. The person gets asked by the desktop or the kernel, not
/// by this program.
pub fn sudo(command: &str) -> Result<(), Error> {
    if command.is_empty() {
        println!("  which command? for example sudo poweroff");
        return Ok(());
    }
    match users::start_with_sudo("prompt", command) {
        Err(Error::NotAllowed) => println!("  the answer was no"),
        program => match program?.wait()? {
            Ending::Exited(_) => {}
            Ending::Crashed => println!("  it crashed"),
            Ending::Stopped => println!("\n  it was stopped"),
        },
    }
    Ok(())
}

/// The name of a user, or the number of one who is gone.
fn name_of(user: u16) -> String {
    let account = users::accounts().find(|account| account.number == user.into());
    account.map_or_else(
        || alloc::format!("nobody ({user})"),
        |account| account.name().into(),
    )
}

fn find(name: &str) -> Result<u16, Error> {
    let mut accounts = users::accounts();
    let account = accounts.find(|account| account.name().eq_ignore_ascii_case(name));
    account
        .map(|account| account.number as u16)
        .ok_or(Error::NotFound)
}

pub fn who() -> Result<(), Error> {
    let Who { user, has_root, .. } = users::who();
    let root = if has_root { ", with root" } else { "" };
    println!("  {}{root}", name_of(user));
    Ok(())
}

/// Lets someone type a password.
fn read_secret(question: &str) -> String {
    print!("  {question}: ");
    let mut text = String::new();
    loop {
        match uno::read_key() {
            '\n' => {
                println!();
                return text;
            }
            '\u{8}' => {
                if text.pop().is_some() {
                    print!("\u{8}");
                }
            }
            key if !key.is_control() && !('\u{F700}'..'\u{F800}').contains(&key) => {
                text.push(key);
                print!("*");
            }
            _ => {}
        }
    }
}

pub fn change_users(action: &str, name: &str) -> Result<(), Error> {
    match action {
        "" => {
            for account in users::accounts() {
                let password = match account.has_password {
                    0 => "no password",
                    _ => "password",
                };
                println!("  {:<33}{password}", account.name());
            }
            Ok(())
        }
        "add" => users::add(name).map(|_| ()),
        "remove" => users::remove(find(name)?),
        "rename" => {
            let (old, new) = split(name);
            users::rename(find(old)?, split(new).0)
        }
        "password" => {
            let user = find(name)?;
            if !users::who().has_root {
                return Err(Error::NotAllowed);
            }
            println!("  nothing means that it takes no password");
            let password = read_secret("new password");
            if password != read_secret("again") {
                println!("  these are not the same, so nothing has changed");
                return Ok(());
            }
            users::set_password(user, &password)
        }
        _ => {
            println!("  users, or users with add, remove, rename or password, and a name");
            Ok(())
        }
    }
}

/// Shows or changes whose a file is, and what others may do with it.
pub fn change_rights(path: &str, change: &str) -> Result<(), Error> {
    let others = match change {
        "" => {
            let rights = users::rights_of(path)?;
            let others = match rights.others {
                rights::READ => "others can read it",
                rights::SHARED => "others can change it",
                _ => "others cannot see it",
            };
            println!("  it belongs to {}, and {others}", name_of(rights.owner));
            return Ok(());
        }
        "private" => rights::PRIVATE,
        "read" => rights::READ,
        "shared" => rights::SHARED,
        // Anything else is the name of a new owner.
        name => {
            let owner = find(name)?;
            let others = users::rights_of(path)?.others;
            return users::set_rights(path, Some(owner), others);
        }
    };
    users::set_rights(path, None, others)
}

/// What someone can take from a program, with the words for it.
const WORDS: [(&str, u32); 5] = [
    ("network", limits::NETWORK),
    ("sound", limits::SOUND),
    ("files", limits::FILES),
    ("sudo", limits::SUDO),
    ("everything", limits::ALL),
];

/// Lists what programs may not do, or changes it for one of them.
pub fn limit(program: &str, word: &str, may: bool) -> Result<(), Error> {
    if program.is_empty() {
        let mut is_none = true;
        for info in users::all_limits() {
            print!("  {} may not use", info.program());
            for (word, bit) in &WORDS[..4] {
                if info.what & bit != 0 {
                    print!(" {word}");
                }
            }
            println!();
            is_none = false;
        }
        if is_none {
            println!("  all programs may do what their users may");
        }
        return Ok(());
    }
    let Some((_, bits)) = WORDS.iter().find(|(name, _)| *name == word) else {
        println!("  what? network, sound, files, sudo or everything");
        return Ok(());
    };
    users::change_limits(program, *bits, !may)?;
    println!("  this counts when {program} starts the next time");
    Ok(())
}

pub fn name_device(name: &str) -> Result<(), Error> {
    if name.is_empty() {
        println!("  {}", users::device_name(&mut [0; _]));
        return Ok(());
    }
    users::set_device_name(name)
}

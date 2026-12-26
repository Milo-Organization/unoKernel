//! The people who use the device, and root, who may do everything.
//!
//! Every program works for one of them, and so do all programs that it starts.
//! `files` and `process` check what they may do. There is always root, and at
//! least one user, called "User" until someone changes that.
//!
//! Passwords keep people out who sit in front of the running device. The disk is
//! not encrypted, so they do not help against someone who takes it out.

pub mod guard;
pub mod limits;
mod password;
mod saved;
pub mod sudo;
mod test;

use crate::abi::{self, AccountInfo, Error, MAX_ACCOUNT_NAME, account, rights};
use crate::process::task;
use crate::storage::unofs::{self, Path, State, is_same_name, is_valid_name};
use password::Password;
pub use saved::lock_changes;
pub use test::self_test;

/// The number of someone. Files have these as their owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct User(pub u16);

impl User {
    pub const ROOT: Self = Self(0);
    /// Nobody has signed in yet. This is not in the list, and owns nothing.
    pub const NOBODY: Self = Self(abi::NOBODY as u16);
    const FIRST: Self = Self(1);

    /// The number that a program has passed.
    pub fn from_code(code: u64) -> Result<Self, Error> {
        u16::try_from(code)
            .map(Self)
            .map_err(|_| Error::BadArgument)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Name {
    bytes: [u8; MAX_ACCOUNT_NAME],
    length: usize,
}

impl Name {
    /// It is also the name of a folder.
    fn new(name: &str) -> Option<Self> {
        let is_fine = is_valid_name(name) && name.trim() == name && name.len() <= MAX_ACCOUNT_NAME;
        is_fine.then(|| {
            let mut bytes = [0; MAX_ACCOUNT_NAME];
            bytes[..name.len()].copy_from_slice(name.as_bytes());
            Self {
                bytes,
                length: name.len(),
            }
        })
    }

    fn as_str(&self) -> &str {
        str::from_utf8(&self.bytes[..self.length]).unwrap_or("")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Account {
    user: User,
    name: Name,
    password: Option<Password>,
}

/// How many there can be, with root.
const MOST: usize = 16;
/// The first one is root.
type Accounts = [Option<Account>; MOST];

const FOLDER: &str = "/users";
/// What stays at the top when the first user gets everything else.
const OF_SYSTEM: [&str; 10] = [
    "accounts.txt",
    "autostart.txt",
    "clock.txt",
    "keyboard.txt",
    "limits.txt",
    "name.txt",
    "programs",
    "settings",
    "users",
    "wifi.txt",
];

/// What a new device starts with.
fn first_accounts() -> Accounts {
    let mut accounts = [None; MOST];
    for (place, name) in ["root", "User"].into_iter().enumerate() {
        accounts[place] = Name::new(name).map(|name| Account {
            user: User(place as u16),
            name,
            password: None,
        });
    }
    accounts
}

/// Makes the folders of the users on a new disk, or on one from before there were
/// users. Needs unoFS.
pub fn init() -> Result<(), Error> {
    limits::init();
    if unofs::state() != State::Ready || saved::is_there()? {
        return Ok(());
    }
    make_folder(&Path::TOP.join(FOLDER)?)?;
    let accounts = first_accounts();
    for account in accounts.iter().flatten().skip(1) {
        make_home(account)?;
    }
    adopt_files(&home_of(&accounts, User::FIRST)?)?;
    // If the power fails before this, all of it starts again.
    saved::store(&accounts)
}

fn make_folder(path: &Path) -> Result<(), Error> {
    match unofs::make_folder(path) {
        Err(Error::AlreadyExists) => Ok(()),
        result => result,
    }
}

fn make_home(account: &Account) -> Result<(), Error> {
    let path = Path::TOP.join(FOLDER)?.join(account.name.as_str())?;
    make_folder(&path)?;
    unofs::set_rights(&path, Some(account.user), rights::PRIVATE)
}

/// Without a disk, nobody has a folder.
pub fn if_there(result: Result<(), Error>) -> Result<(), Error> {
    match result {
        Err(Error::NoStorage | Error::NotFormatted) => Ok(()),
        result => result,
    }
}

/// Everything on the disk was made by the one person who used it.
fn adopt_files(home: &Path) -> Result<(), Error> {
    let mut place = 0;
    while let Some((next, entry)) = unofs::list(&Path::TOP, place)? {
        place = next;
        let name = entry.name();
        if OF_SYSTEM.iter().any(|other| is_same_name(other, name)) {
            continue;
        }
        let path = Path::TOP.join(name)?;
        give_all(&path, User::FIRST)?;
        match unofs::move_to(&path, &home.join(name)?) {
            // Too deep now, or there twice. They can still use it where it is.
            Err(Error::BadName | Error::AlreadyExists) => {}
            result => result?,
        }
    }
    Ok(())
}

/// Gives someone a file, or a folder with all that is in it.
fn give_all(path: &Path, user: User) -> Result<(), Error> {
    unofs::set_rights(path, Some(user), rights::READ)?;
    if !unofs::describe(path)?.is_folder() {
        return Ok(());
    }
    let mut place = 0;
    while let Some((next, entry)) = unofs::list(path, place)? {
        give_all(&path.join(entry.name())?, user)?;
        place = next;
    }
    Ok(())
}

fn find(accounts: &Accounts, user: User) -> Result<&Account, Error> {
    let mut all = accounts.iter().flatten();
    all.find(|account| account.user == user)
        .ok_or(Error::NotFound)
}

fn home_of(accounts: &Accounts, user: User) -> Result<Path, Error> {
    let name = find(accounts, user)?.name;
    Path::TOP.join(FOLDER)?.join(name.as_str())
}

/// Describes an account for programs. The first place is zero.
pub fn describe(place: u64) -> Result<AccountInfo, Error> {
    let accounts = saved::load()?;
    let place = usize::try_from(place).map_err(|_| Error::NotFound)?;
    let account = accounts.iter().flatten().nth(place);
    let account = account.ok_or(Error::NotFound)?;
    Ok(AccountInfo {
        number: account.user.0.into(),
        has_password: account.password.is_some().into(),
        name_length: account.name.length as u32,
        name_bytes: account.name.bytes,
    })
}

/// Does it take a password to act as this user?
fn needs_password(user: User) -> Result<bool, Error> {
    Ok(find(&saved::load()?, user)?.password.is_some())
}

/// Lets the running program work for a user, if the password is right. If that is
/// someone else than before, all programs of the one before end.
pub fn sign_in(user: User, password: &str) -> Result<(), Error> {
    let before = task::account();
    let mut home = Path::TOP;
    if user != User::NOBODY {
        // Nobody works as root all the time. That is what sudo is for.
        if user == User::ROOT {
            return Err(Error::BadArgument);
        }
        let accounts = saved::load()?;
        password::check(find(&accounts, user)?.password.as_ref(), password)?;
        home = home_of(&accounts, user)?;
    }
    if user == before {
        return Ok(());
    }
    task::set_account(user);
    if before != User::ROOT && before != User::NOBODY {
        task::stop_all_of(before);
    }
    // Without a disk, there are no folders.
    let is_there = unofs::describe(&home).is_ok_and(|entry| entry.is_folder());
    task::set_folder(if is_there { home } else { Path::TOP });
    Ok(())
}

/// The only user who could be meant, if there is no password either.
pub fn only_user() -> Option<User> {
    let accounts = saved::load().ok()?;
    let mut users = accounts.iter().flatten().skip(1);
    let first = users.next()?;
    (first.password.is_none() && users.next().is_none()).then_some(first.user)
}

/// The user with this name.
pub fn find_name(name: &str) -> Result<User, Error> {
    let accounts = saved::load()?;
    let mut all = accounts.iter().flatten();
    let account = all.find(|account| is_same_name(account.name.as_str(), name));
    account.map(|account| account.user).ok_or(Error::NotFound)
}

/// Changes an account in one of the ways in `abi::account`, and returns its
/// number. This is only for root.
pub fn change(how: u64, user: u64, text: &str) -> Result<User, Error> {
    if task::user() != User::ROOT {
        return Err(Error::NotAllowed);
    }
    let _guard = saved::lock_changes();
    let mut accounts = saved::load()?;
    let user = if how == account::ADD {
        add(&mut accounts, text)?
    } else {
        User::from_code(user)?
    };
    let old = *find(&accounts, user)?;
    let mut slots = accounts.iter_mut();
    let slot = slots.find(|slot| **slot == Some(old));
    let slot = slot.ok_or(Error::NotFound)?;
    match how {
        account::ADD => if_there(make_home(&old))?,
        account::SET_PASSWORD => {
            let password = match text {
                "" => None,
                text => Some(Password::new(text)?),
            };
            *slot = Some(Account { password, ..old });
        }
        account::RENAME => {
            let name = Name::new(text).ok_or(Error::BadName)?;
            *slot = Some(Account { name, ..old });
            if user == User::ROOT {
                return Err(Error::BadArgument);
            }
            let is_taken = find_name(text).is_ok_and(|other| other != user);
            if is_taken {
                return Err(Error::AlreadyExists);
            }
            let folder = Path::TOP.join(FOLDER)?;
            let (from, to) = (folder.join(old.name.as_str())?, folder.join(text)?);
            if_there(unofs::move_to(&from, &to))?;
            // If this fails, the folder has to fit to the old name again.
            return saved::store(&accounts).map(|()| user).inspect_err(|_| {
                let _ = unofs::move_to(&to, &from);
            });
        }
        account::REMOVE => {
            // Someone has to be left, and whoever works right now can stay.
            if user == User::ROOT || user == task::account() {
                return Err(Error::BadArgument);
            }
            *slot = None;
            let home = Path::TOP.join(FOLDER)?.join(old.name.as_str())?;
            match unofs::set_rights(&home, Some(User::ROOT), rights::PRIVATE) {
                Err(Error::NotFound) => {}
                result => if_there(result)?,
            }
            task::stop_all_of(user);
        }
        _ => return Err(Error::BadArgument),
    }
    saved::store(&accounts).map(|()| user)
}

/// Adds someone to the list, with a number that nobody has.
fn add(accounts: &mut Accounts, name: &str) -> Result<User, Error> {
    let new = Name::new(name).ok_or(Error::BadName)?;
    let mut all = accounts.iter().flatten();
    if all.any(|account| is_same_name(account.name.as_str(), name)) {
        return Err(Error::AlreadyExists);
    }
    // A folder of someone who is gone stays theirs.
    let home = Path::TOP.join(FOLDER)?.join(name)?;
    if unofs::describe(&home).is_ok() {
        return Err(Error::AlreadyExists);
    }
    let last = accounts.iter().flatten().map(|account| account.user.0);
    let number = last.max().unwrap_or(0) + 1;
    if number == User::NOBODY.0 {
        return Err(Error::Full);
    }
    // Free places are only at the end, so the order stays.
    let place = accounts.iter().rposition(|place| place.is_some());
    let mut place = place.map_or(0, |place| place + 1);
    if place == MOST {
        place = accounts
            .iter()
            .position(|place| place.is_none())
            .ok_or(Error::Full)?;
    }
    accounts[place] = Some(Account {
        user: User(number),
        name: new,
        password: None,
    });
    Ok(User(number))
}

pub use saved::{device_name, set_device_name};

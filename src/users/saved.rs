//! Where accounts are kept: in a file that only root can read, with a line for
//! each one. It has the number, how the password is saved, and the name.

use super::password::Password;
use super::{Account, Accounts, MOST, Name, User, first_accounts};
use crate::abi::{BLOCK_SIZE, Error, MAX_ACCOUNT_NAME};
use crate::process::task;
use crate::storage::unofs::{self, Path};
use crate::util::sync::{SpinGuard, SpinLock};
use core::fmt::Write;

const FILE: &str = "/accounts.txt";
const NAME_FILE: &str = "/name.txt";
/// What a device is called until someone changes that.
const FIRST_NAME: &str = "miloOS";

/// For a device without a disk, where all of it is gone after turning it off.
static UNSAVED: SpinLock<Option<Accounts>> = SpinLock::new(None);
static CHANGES: SpinLock<()> = SpinLock::new(());

/// Only one task may change accounts at a time.
pub fn lock_changes() -> SpinGuard<'static, ()> {
    loop {
        if let Some(guard) = CHANGES.try_lock() {
            return guard;
        }
        task::give_way();
    }
}

fn path(file: &str) -> Path {
    Path::TOP.join(file).expect("the path is fine")
}

/// Nothing is saved without a disk, and that is not a problem.
fn has_no_disk(error: Error) -> bool {
    matches!(error, Error::NoStorage | Error::NotFormatted)
}

pub fn is_there() -> Result<bool, Error> {
    match unofs::describe(&path(FILE)) {
        Ok(_) => Ok(true),
        Err(Error::NotFound) => Ok(false),
        Err(error) => Err(error),
    }
}

/// If the file is damaged, this is an error, so that nobody gets in without a
/// password because of that.
pub fn load() -> Result<Accounts, Error> {
    let mut buffer = [0; BLOCK_SIZE];
    match unofs::read(&path(FILE), 0, &mut buffer) {
        Ok(count) => parse(&buffer[..count]).ok_or(Error::Damaged),
        Err(Error::NotFound) => Ok(first_accounts()),
        Err(error) if has_no_disk(error) => Ok(UNSAVED.lock().unwrap_or_else(first_accounts)),
        Err(error) => Err(error),
    }
}

pub fn store(accounts: &Accounts) -> Result<(), Error> {
    let mut text = Buffer {
        bytes: [0; BLOCK_SIZE],
        length: 0,
    };
    write(accounts, &mut text).map_err(|_| Error::Full)?;
    match unofs::replace_secret(&path(FILE), &text.bytes[..text.length]) {
        Err(error) if has_no_disk(error) => {
            *UNSAVED.lock() = Some(*accounts);
            Ok(())
        }
        result => result,
    }
}

struct Buffer {
    bytes: [u8; BLOCK_SIZE],
    length: usize,
}

impl Write for Buffer {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.length + text.len();
        let part = self.bytes.get_mut(self.length..end);
        part.ok_or(core::fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.length = end;
        Ok(())
    }
}

fn write(accounts: &Accounts, text: &mut Buffer) -> core::fmt::Result {
    for account in accounts.iter().flatten() {
        write!(text, "{} ", account.user.0)?;
        match &account.password {
            None => write!(text, "- - -")?,
            Some(password) => {
                write!(text, "{} ", password.rounds)?;
                for byte in password.salt {
                    write!(text, "{byte:02x}")?;
                }
                write!(text, " ")?;
                for byte in password.result {
                    write!(text, "{byte:02x}")?;
                }
            }
        }
        writeln!(text, " {}", account.name.as_str())?;
    }
    Ok(())
}

fn parse(data: &[u8]) -> Option<Accounts> {
    let mut accounts = [None; MOST];
    for (place, line) in str::from_utf8(data).ok()?.lines().enumerate() {
        let account = parse_line(line)?;
        let mut others = accounts.iter().flatten();
        if others.any(|other: &Account| other.user == account.user) {
            return None;
        }
        *accounts.get_mut(place)? = Some(account);
    }
    let is_right = accounts[0].is_some_and(|account| account.user == User::ROOT);
    (is_right && accounts[1].is_some()).then_some(accounts)
}

fn parse_line(line: &str) -> Option<Account> {
    let mut parts = line.splitn(5, ' ');
    let user = User(parts.next()?.parse().ok()?);
    let [rounds, salt, result] = [parts.next()?, parts.next()?, parts.next()?];
    let password = match (rounds, salt, result) {
        ("-", "-", "-") => None,
        _ => Some(Password {
            rounds: rounds
                .parse()
                .ok()
                .filter(|rounds| (Password::FEWEST..=Password::MOST).contains(rounds))?,
            salt: parse_bytes(salt)?,
            result: parse_bytes(result)?,
        }),
    };
    (user != User::NOBODY).then_some(Account {
        user,
        name: Name::new(parts.next()?)?,
        password,
    })
}

fn parse_bytes<const N: usize>(text: &str) -> Option<[u8; N]> {
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    if pairs.len() != N || !rest.is_empty() {
        return None;
    }
    let mut bytes = [0; N];
    for (byte, pair) in bytes.iter_mut().zip(pairs) {
        let [high, low] = pair.map(|digit| char::from(digit).to_digit(16));
        *byte = (high? * 16 + low?) as u8;
    }
    Some(bytes)
}

/// What other devices could call this one: letters, digits, and lines between them.
fn is_device_name(name: &str) -> bool {
    let is_fine = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let has_line_at_end = name.starts_with('-') || name.ends_with('-');
    (1..=MAX_ACCOUNT_NAME).contains(&name.len()) && name.chars().all(is_fine) && !has_line_at_end
}

/// Puts the name of the device into a buffer.
pub fn device_name(buffer: &mut [u8; MAX_ACCOUNT_NAME]) -> &str {
    let count = unofs::read(&path(NAME_FILE), 0, buffer).unwrap_or(0);
    let name = str::from_utf8(&buffer[..count]).unwrap_or("");
    if is_device_name(name) {
        name
    } else {
        FIRST_NAME
    }
}

pub fn set_device_name(name: &str) -> Result<(), Error> {
    if task::user() != User::ROOT {
        return Err(Error::NotAllowed);
    }
    if !is_device_name(name) {
        return Err(Error::BadName);
    }
    let data = &mut unofs::from_slice(name.as_bytes());
    unofs::replace(&path(NAME_FILE), name.len() as u64, data)
}

pub fn self_test() {
    let mut accounts = first_accounts();
    accounts[5] = Some(Account {
        user: User(300),
        name: Name::new("Zoë K").expect("the name is fine"),
        password: Some(Password {
            rounds: 123_456,
            salt: [0xA5; 16],
            result: core::array::from_fn(|i| i as u8),
        }),
    });
    let mut text = Buffer {
        bytes: [0; BLOCK_SIZE],
        length: 0,
    };
    write(&accounts, &mut text).expect("there is room");
    let text = &text.bytes[..text.length];
    let read = parse(text).expect("it was just written");
    assert!(read.iter().flatten().eq(accounts.iter().flatten()));
    // Whatever is damaged or missing, nobody loses a password.
    for length in 0..text.len() - 1 {
        let password = parse(&text[..length]).map(|accounts| accounts[2]);
        assert!(password.is_none_or(|last| last.is_none_or(|last| last.password.is_some())));
    }
    for wrong in [
        "",
        "0 - - - root\n",
        "1 - - - User\n0 - - - root\n",
        "0 - - - root\n1 - - User\n",
        "0 - - - root\n1 - - - User\n1 - - - Other\n",
        "0 - - - root\n1 5 a5 00 User\n",
        "0 - - - root\n65535 - - - User\n",
        "0 - - - root\n1 - - - a/b\n",
    ] {
        assert_eq!(parse(wrong.as_bytes()), None, "{wrong}");
    }

    for (name, is_fine) in [
        ("miloOS", true),
        ("my-pc-2", true),
        ("-a", false),
        ("a b", false),
    ] {
        assert_eq!(is_device_name(name), is_fine);
    }
    assert_eq!(device_name(&mut [0; _]), FIRST_NAME);
    assert_eq!(set_device_name("a b"), Err(Error::BadName));
    assert_eq!(set_device_name("Desk-1"), Ok(()));
    assert_eq!(device_name(&mut [0; _]), "Desk-1");
    assert_eq!(unofs::remove(&path(NAME_FILE)), Ok(()));
}

//! Users, sudo, and what programs may do.
//!
//! Every program works for the user who has started it, and may only change what
//! belongs to that user. Many calls fail with `Error::NotAllowed` because of that.
//! If a program needs more, it can ask for it with `sudo`.

use super::abi::{self, MAX_ACCOUNT_NAME, MAX_NAME};
pub use super::abi::{AccountInfo, LimitInfo, NOBODY, Question, account, limits, rights};
use super::screen::Wait;
use super::{Error, Program, call};
use core::fmt::Write;

fn text(text: &str) -> [u64; 2] {
    [text.as_ptr() as u64, text.len() as u64]
}

/// Who a program works for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Who {
    /// Zero is root, and `NOBODY` means that nobody has signed in.
    pub user: u16,
    pub has_root: bool,
    /// What it may not do, some of the numbers in `limits` together.
    pub limits: u32,
}

/// Who a program works for, by the number of its task. Zero is the running one.
pub fn who_has(task: u64) -> Result<Who, Error> {
    // SAFETY: this takes no addresses.
    let code = unsafe { call(abi::WHO, [task, 0, 0, 0]) }?;
    Ok(Who {
        user: code as u16,
        has_root: code >> 16 & 1 != 0,
        limits: (code >> 32) as u32,
    })
}

pub fn who() -> Who {
    // The kernel always knows the running program.
    who_has(0).unwrap_or(Who {
        user: NOBODY as u16,
        has_root: false,
        limits: 0,
    })
}

/// Everyone who can use the device. The first one is root.
pub fn accounts() -> impl Iterator<Item = AccountInfo> {
    (0..).map_while(|place| {
        let mut info = AccountInfo::EMPTY;
        // SAFETY: the kernel fills this in.
        unsafe { call(abi::ACCOUNT, [place, &raw mut info as u64, 0, 0]) }.ok()?;
        Some(info)
    })
}

/// A path that fits without allocating memory.
#[derive(Clone, Copy, Debug)]
pub struct Folder {
    bytes: [u8; MAX_NAME],
    length: usize,
}

impl Default for Folder {
    /// An empty path.
    fn default() -> Self {
        Self {
            bytes: [0; MAX_NAME],
            length: 0,
        }
    }
}

impl Folder {
    pub fn as_str(&self) -> &str {
        str::from_utf8(&self.bytes[..self.length]).unwrap_or("/")
    }
}

impl Write for Folder {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.length + text.len();
        let part = self.bytes.get_mut(self.length..end);
        part.ok_or(core::fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.length = end;
        Ok(())
    }
}

/// The folder that belongs to the user of this program, without a slash at the
/// end. Without a user or a disk, it does not exist.
pub fn home() -> Folder {
    let user = who().user;
    let account = accounts().find(|account| account.number == u32::from(user));
    let mut folder = Folder::default();
    // Names of users are short enough.
    let _ = write!(
        folder,
        "/users/{}",
        account.as_ref().map_or("", |account| account.name())
    );
    folder
}

/// Asks the person to let this program do everything until it ends, and waits for
/// the answer. The text says what that is for, like "install a program". Without
/// a yes, this is `Error::NotAllowed`.
///
/// Programs that this one starts later have root as well.
pub fn sudo(reason: &str) -> Result<(), Error> {
    let [address, length] = text(reason);
    // SAFETY: the kernel only reads the text.
    unsafe { call(abi::SUDO, [address, length, 0, 0]) }.map(|_| ())
}

/// The same for another program, which gets started after a yes. The person sees
/// its name and the argument. This one does not get any rights.
pub fn start_with_sudo(name: &str, argument: &str) -> Result<Program, Error> {
    let ([name, name_length], [argument, length]) = (text(name), text(argument));
    // SAFETY: the kernel only reads the texts.
    let id = unsafe { call(abi::START_SUDO, [name, name_length, argument, length]) }?;
    Ok(Program(id))
}

fn change(how: u64, user: u16, name: &str) -> Result<u16, Error> {
    let [address, length] = text(name);
    // SAFETY: as above.
    let user = unsafe { call(abi::CHANGE_ACCOUNT, [how, user.into(), address, length]) }?;
    Ok(user as u16)
}

/// Adds a user without a password, and returns the number. Like all changes, this
/// needs root.
pub fn add(name: &str) -> Result<u16, Error> {
    change(account::ADD, 0, name)
}

pub fn rename(user: u16, name: &str) -> Result<(), Error> {
    change(account::RENAME, user, name).map(|_| ())
}

/// Changes the password of a user, or of root for sudo. An empty one means that it
/// takes none.
pub fn set_password(user: u16, password: &str) -> Result<(), Error> {
    change(account::SET_PASSWORD, user, password).map(|_| ())
}

/// Takes a user out of the list. Their files stay, but only root gets to them.
pub fn remove(user: u16) -> Result<(), Error> {
    change(account::REMOVE, user, "").map(|_| ())
}

/// What the device is called.
pub fn device_name(buffer: &mut [u8; MAX_ACCOUNT_NAME]) -> &str {
    let (address, size) = (buffer.as_mut_ptr() as u64, buffer.len() as u64);
    // SAFETY: the buffer has this size.
    let length = unsafe { call(abi::DEVICE_NAME, [0, address, size, 0]) };
    str::from_utf8(&buffer[..length.unwrap_or(0) as usize]).unwrap_or("")
}

/// Letters, digits, and lines between them, at most 32. This needs root.
pub fn set_device_name(name: &str) -> Result<(), Error> {
    let [address, length] = text(name);
    // SAFETY: the kernel only reads the name.
    unsafe { call(abi::DEVICE_NAME, [1, address, length, 0]) }.map(|_| ())
}

/// All programs that may not do everything that their users may.
pub fn all_limits() -> impl Iterator<Item = LimitInfo> {
    (0..).map_while(|place| {
        let mut info = LimitInfo::EMPTY;
        // SAFETY: the kernel fills this in.
        unsafe { call(abi::LIMIT, [place, &raw mut info as u64, 0, 0]) }.ok()?;
        Some(info)
    })
}

/// Takes something from a program, or gives it back, from its next start on. Takes
/// its name or path, and some of the numbers in `limits` together. This needs root.
pub fn change_limits(program: &str, what: u32, is_taken: bool) -> Result<(), Error> {
    let [address, length] = text(program);
    // SAFETY: the kernel only reads the name.
    unsafe {
        call(
            abi::SET_LIMIT,
            [address, length, what.into(), is_taken.into()],
        )
    }
    .map(|_| ())
}

/// Whose a file is, and what others may do with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rights {
    pub owner: u16,
    /// One of the numbers in `rights`.
    pub others: u8,
}

pub fn rights_of(path: &str) -> Result<Rights, Error> {
    let [address, length] = text(path);
    // SAFETY: the kernel only reads the path.
    let code = unsafe { call(abi::RIGHTS, [address, length, 0, 0]) }?;
    Ok(Rights {
        owner: code as u16,
        others: (code >> 16) as u8,
    })
}

/// Changes what others may do with a file or folder, and whose it is unless there
/// is no new owner. Only root can give things to someone else.
pub fn set_rights(path: &str, owner: Option<u16>, others: u8) -> Result<(), Error> {
    let [address, length] = text(path);
    let owner = owner.map_or(abi::FOREVER, u64::from);
    // SAFETY: as above.
    unsafe { call(abi::SET_RIGHTS, [address, length, owner, others.into()]) }.map(|_| ())
}

/// For the program that has the screen, and speaks for the kernel there: it lets
/// people sign in, and asks them if a program may have root.
pub mod guard {
    use super::{Error, Question, Wait, abi, call, text};

    /// Makes this program the guard. It has to come with the system, and to be
    /// started by the kernel's prompt.
    pub fn start() -> Result<(), Error> {
        // SAFETY: this takes no addresses.
        unsafe { call(abi::GUARD, [0; 4]) }.map(|_| ())
    }

    /// Lets this program work for a user, in the folder of that user. All programs
    /// of the one before end. For the same user, this only checks the password.
    pub fn sign_in(user: u16, password: &str) -> Result<(), Error> {
        let [address, length] = text(password);
        // SAFETY: the kernel only reads the password.
        unsafe { call(abi::SIGN_IN, [user.into(), address, length, 0]) }.map(|_| ())
    }

    /// Lets this program work for nobody, until someone signs in.
    pub fn sign_out() -> Result<(), Error> {
        sign_in(abi::NOBODY as u16, "")
    }

    /// For `Wait::any`: until the open question is not the one with this number any
    /// more. Zero means that there is none yet.
    pub fn other_question(than: u64) -> Wait<'static> {
        Wait::new(abi::Source::QUESTION, than)
    }

    /// What someone has to decide right now.
    pub fn question() -> Option<Question> {
        let mut question = Question::EMPTY;
        // SAFETY: the kernel fills this in.
        unsafe { call(abi::QUESTION, [&raw mut question as u64, 0, 0, 0]) }.ok()?;
        Some(question)
    }

    /// Answers it. A yes may need root's password. If that is wrong, the question
    /// stays.
    pub fn answer(id: u64, is_yes: bool, password: &str) -> Result<(), Error> {
        let [address, length] = text(password);
        // SAFETY: as above.
        unsafe { call(abi::ANSWER, [id, is_yes.into(), address, length]) }.map(|_| ())
    }
}

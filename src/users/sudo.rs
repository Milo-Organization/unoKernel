//! Sudo: how a program gets root. It asks for it, and the person in front of the
//! device decides, not the program. The answer comes through the guard or the
//! kernel's prompt, so the program never sees a password.

use super::{User, guard, limits, password, saved};
use crate::abi::{self, Error, Question};
use crate::process::task;
use crate::storage::unofs::Path;
use crate::util::sync::SpinLock;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Someone has to decide this. There is only one at a time.
struct Open {
    question: Question,
    answer: Option<bool>,
}

static OPEN: SpinLock<Option<Open>> = SpinLock::new(None);
static LAST_ID: AtomicU64 = AtomicU64::new(0);
/// The kernel's prompt waits for a program, and can ask in the meantime.
static PROMPT: AtomicBool = AtomicBool::new(false);

/// After this many times no, a program does not get to ask again.
const MOST_REFUSALS: u8 = 3;

/// What a program wants to start with root.
pub struct Start<'a> {
    pub name: &'a str,
    pub origin: Option<&'a Path>,
}

/// Copies text without anything that could make it look like something else. If it
/// is too long, the end shows that.
fn copy(text: &str, to: &mut [u8]) -> u32 {
    const MORE: &str = "...";
    let is_strange = |c: char| {
        c.is_control()
            || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}')
    };
    let mut length = 0;
    let characters = text.chars().map(|c| if is_strange(c) { '?' } else { c });
    for character in characters {
        if length + character.len_utf8() > to.len() - MORE.len() {
            to[length..length + MORE.len()].copy_from_slice(MORE.as_bytes());
            return (length + MORE.len()) as u32;
        }
        length += character.encode_utf8(&mut to[length..]).len();
    }
    length as u32
}

/// Is there anyone who can answer?
fn is_answered() -> bool {
    guard::is_there() || PROMPT.load(Ordering::Relaxed)
}

/// Lets the person decide whether something may have root, and waits for that.
/// Without `start`, it is the running program itself, and the text says why. With
/// it, the text is the argument.
pub fn ask(start: Option<Start>, text: &str) -> Result<(), Error> {
    if task::user() == User::ROOT {
        return Ok(());
    }
    if task::account() == User::NOBODY || task::refusals() >= MOST_REFUSALS {
        return Err(Error::NotAllowed);
    }
    limits::check(abi::limits::SUDO)?;
    let mut question = Question::EMPTY;
    question.id = LAST_ID.fetch_add(1, Ordering::Relaxed) + 1;
    question.task = task::current_id();
    question.is_start = start.is_some().into();
    let (name, origin) = (task::current_name(), task::origin().0);
    let start = start.unwrap_or(Start {
        name: name.as_str(),
        origin: origin.as_ref(),
    });
    let program = start.origin.map_or(start.name, |path| path.as_str());
    question.program_length = copy(program, &mut question.program);
    question.text_length = copy(text, &mut question.text);

    let id = question.id;
    let mut is_open = false;
    let has_place = task::wait_for(None, || {
        let mut open = OPEN.lock();
        if open.is_none() && is_answered() {
            *open = Some(Open {
                question,
                answer: None,
            });
            is_open = true;
        }
        is_open || !is_answered()
    });
    if !is_open {
        return Err(if has_place {
            Error::NotAllowed
        } else {
            Error::Stopping
        });
    }
    task::notify();
    let mut answer = None;
    let is_over = task::wait_for(None, || {
        answer = OPEN.lock().as_ref().and_then(|open| open.answer);
        answer.is_some() || !is_answered()
    });
    let mut open = OPEN.lock();
    if open.as_ref().is_some_and(|open| open.question.id == id) {
        *open = None;
    }
    drop(open);
    task::notify();
    match answer {
        Some(true) => Ok(()),
        Some(false) => {
            task::count_refusal();
            Err(Error::NotAllowed)
        }
        None if is_over => Err(Error::NotAllowed),
        None => Err(Error::Stopping),
    }
}

/// The number of the question that is still open, or zero.
pub fn open_id() -> u64 {
    let open = OPEN.lock();
    let open = open.as_ref().filter(|open| open.answer.is_none());
    open.map_or(0, |open| open.question.id)
}

/// Does the prompt have to ask, because there is no guard?
pub fn is_for_prompt() -> bool {
    open_id() != 0 && !guard::is_there()
}

/// Says whether the prompt can ask right now.
pub fn set_prompt(can_ask: bool) {
    PROMPT.store(can_ask, Ordering::Relaxed);
    task::notify();
}

pub fn question() -> Result<Question, Error> {
    let needs_password = needs_password();
    let open = OPEN.lock();
    let open = open.as_ref().filter(|open| open.answer.is_none());
    let mut question = open.ok_or(Error::NotFound)?.question;
    question.needs_password = needs_password.into();
    Ok(question)
}

/// Checks root's password.
pub fn check_password(text: &str) -> Result<(), Error> {
    let accounts = saved::load()?;
    let root = super::find(&accounts, User::ROOT)?;
    password::check(root.password.as_ref(), text)
}

/// Does a yes take root's password?
pub fn needs_password() -> bool {
    // If this fails, a yes would fail as well, so just say that it takes one.
    super::needs_password(User::ROOT).unwrap_or(true)
}

/// Answers a question for the person. A wrong password is no answer.
pub fn answer(id: u64, is_yes: bool, password: &str) -> Result<(), Error> {
    if id == 0 || open_id() != id {
        return Err(Error::NotFound);
    }
    if is_yes {
        check_password(password)?;
    }
    // Checking takes a while, and it could be another question now.
    decide(id, is_yes)
}

/// Answers a question after someone has checked the password.
pub fn decide(id: u64, is_yes: bool) -> Result<(), Error> {
    let mut open = OPEN.lock();
    let open = open.as_mut().filter(|open| open.question.id == id);
    open.ok_or(Error::NotFound)?.answer = Some(is_yes);
    task::notify();
    Ok(())
}

pub fn self_test() {
    let mut buffer = [0; 12];
    let mut show = |text: &str| {
        let length = copy(text, &mut buffer) as usize;
        str::from_utf8(&buffer[..length]).map(|text| text.len())
    };
    assert_eq!(show("short"), Ok(5));
    assert_eq!(show("123456789"), Ok(9));
    assert_eq!(show("1234567890"), Ok(12));
    assert_eq!(show("12345678\u{E9}"), Ok(11));
    let length = copy("a\nb\u{202E}", &mut buffer) as usize;
    assert_eq!(&buffer[..length], b"a?b?");
}

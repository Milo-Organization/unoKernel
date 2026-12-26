//! For the program that has the screen, and speaks for the kernel there: it lets
//! people sign in, and asks them if a program may have root.

use super::text;
use crate::abi::Question;
use crate::interface::screen::Wait;
use crate::{Error, abi, call};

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

//! The questions that the settings ask in a dialog, and what their answers do.
//! Most of it is up to root, so the person gets asked for that first.

use super::Settings;
use super::view::Network;
use alloc::format;
use alloc::string::{String, ToString};
use uno::Error;
use uno::icons::Icon;
use uno::users::{self, account};
use uno::widgets::{Dialog, Kind, Question, TextField};

/// What a question is about.
#[derive(Clone, PartialEq, Debug)]
pub enum About {
    Join(Network),
    NewUser,
    /// The number of someone, and what is already typed if this is the second time.
    Password(u16, Option<String>),
    Rename(u16),
    Remove(u16),
    DeviceName,
}

/// The words of a question.
#[derive(Clone)]
pub struct Words {
    pub icon: Icon,
    pub title: String,
    pub text: &'static str,
    /// The first one is always "Cancel".
    pub button: &'static str,
}

/// A question that is open.
#[derive(Clone)]
pub struct Asking {
    pub about: About,
    pub dialog: Dialog,
    pub words: Words,
}

impl Words {
    /// Lets someone see or answer the question.
    pub fn with<R>(&self, action: impl FnOnce(&Question) -> R) -> R {
        action(&Question {
            icon: Some(self.icon),
            title: &self.title,
            text: self.text,
            buttons: &[("Cancel", Kind::Text), (self.button, Kind::Filled)],
        })
    }
}

impl Asking {
    /// `name` is of the thing that it is about.
    pub fn new(about: About, name: &str) -> Self {
        let (icon, title, text, button) = match &about {
            About::Join(_) => (
                Icon::LOCK,
                format!("Join {name}"),
                "Enter the password of this network.",
                "Join",
            ),
            About::NewUser => (
                Icon::PERSON,
                "Add a user".to_string(),
                "What is the name? There is no password at first.",
                "Add",
            ),
            About::Password(_, None) => (
                Icon::LOCK,
                format!("New password for {name}"),
                "Leave it empty for no password at all.",
                "Next",
            ),
            About::Password(_, Some(_)) => (
                Icon::LOCK,
                format!("New password for {name}"),
                "Type it again, so that it is what you think it is.",
                "Change",
            ),
            About::Rename(_) => (
                Icon::EDIT,
                format!("Rename {name}"),
                "The folder in /users gets the new name too.",
                "Rename",
            ),
            About::Remove(_) => (
                Icon::DELETE,
                format!("Remove {name}?"),
                "Nobody can sign in with this name any more. The files stay, but only root gets \
                 to them.",
                "Remove",
            ),
            About::DeviceName => (
                Icon::MEMORY,
                "Name this device".to_string(),
                "Letters, digits, and lines between them.",
                "Change",
            ),
        };
        let dialog = match &about {
            About::Join(_) | About::Password(..) => Dialog::typing(TextField::secret()),
            About::NewUser => Dialog::typing(TextField::new("")),
            About::Rename(_) | About::DeviceName => Dialog::typing(TextField::new(name)),
            About::Remove(_) => Dialog::asking(0),
        };
        Self {
            about,
            dialog,
            words: Words {
                icon,
                title,
                text,
                button,
            },
        }
    }
}

/// Does something that only root may do. If this program does not have that yet,
/// the person gets asked, once until the window closes.
pub fn as_root<R>(reason: &str, action: impl Fn() -> Result<R, Error>) -> Result<R, Error> {
    if !users::who().has_root {
        users::sudo(reason)?;
    }
    action()
}

/// Says what went wrong with a name or a password.
fn reason(error: Error) -> String {
    match error {
        Error::NotAllowed => "Nothing has changed, because only root may do that".into(),
        Error::BadName => "This cannot be a name here".into(),
        Error::AlreadyExists => {
            "Someone has this name already, or a folder in /users has it".into()
        }
        Error::Full => "There are too many users".into(),
        error => error.to_string(),
    }
}

impl Settings {
    /// Opens a question. `name` is of the thing that it is about.
    pub(super) fn ask(&mut self, about: About, name: &str) {
        self.view.asking = Some(Asking::new(about, name));
        self.view.message.clear();
        self.is_dirty = true;
    }

    /// Someone clicked a button of the question.
    pub(super) fn answer(&mut self, button: usize) {
        self.is_dirty = true;
        let Some(asking) = self.view.asking.take() else {
            return;
        };
        if button != 1 {
            return;
        }
        let typed: String = asking.dialog.text().collect();
        let name = typed.trim();
        let accounts = "change who can use this device";
        let result = match asking.about {
            About::Join(network) => return self.join(&network.name, &typed),
            About::Password(user, None) => {
                let name = self.view.model.name_of(user).to_string();
                return self.ask(About::Password(user, Some(typed)), &name);
            }
            About::Password(user, Some(first)) => {
                if first != typed {
                    return self.say("These were not the same, so nothing has changed".into());
                }
                as_root(accounts, || users::set_password(user, &typed)).map(|()| {
                    match (user, typed.is_empty()) {
                        (0, true) => "Sudo only takes a yes now".into(),
                        (0, false) => "Sudo takes this password from now on".into(),
                        (_, true) => "This user has no password any more".into(),
                        (_, false) => "The new password counts from now on".into(),
                    }
                })
            }
            About::NewUser => as_root(accounts, || users::add(name))
                .map(|_| format!("{name} can sign in now, also from the lock screen")),
            About::Rename(user) => as_root(accounts, || users::rename(user, name))
                .map(|()| format!("The name is {name} now")),
            About::Remove(user) => {
                as_root(accounts, || users::remove(user)).map(|()| "Removed".into())
            }
            About::DeviceName => as_root("change the name of this device", || {
                users::set_device_name(name)
            })
            .map(|()| format!("This device is called {name} now")),
        };
        self.say(result.unwrap_or_else(reason));
        self.refresh();
    }

    /// The buttons next to someone.
    pub(super) fn change_account(&mut self, how: u64, user: u16) {
        let name = self.view.model.name_of(user).to_string();
        let about = match how {
            account::RENAME => About::Rename(user),
            account::REMOVE => About::Remove(user),
            _ => About::Password(user, None),
        };
        self.ask(about, &name);
    }

    /// Takes something from the program that is open, or gives it back.
    pub(super) fn toggle_limit(&mut self, what: u32) {
        let Some(program) = self.view.program().cloned() else {
            return;
        };
        let is_taken = program.limits & what == 0;
        let result = as_root("change what programs may do", || {
            users::change_limits(&program.path, what, is_taken)
        });
        self.say(match result {
            Ok(()) => format!("This counts when {} starts the next time", program.name),
            Err(error) => reason(error),
        });
        self.refresh();
        self.view.follow_limits(false);
    }
}

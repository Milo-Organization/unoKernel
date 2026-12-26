//! What is known about the running task, and what it may do.

use super::{State, TASKS, current, with_current, with_leader};
use crate::storage::unofs::Path;
use crate::users::User;
use crate::util::text::Text;

/// The number of the running program, or of the running task of the kernel.
pub fn current_id() -> u64 {
    with_leader(|task| task.id)
}

/// The same for the thread that runs, which has its own number.
pub fn current_thread_id() -> u64 {
    with_current(|task| task.id)
}

pub fn current_name() -> Text {
    with_leader(|task| task.name)
}

/// The folder that the running program is in.
pub fn folder() -> Path {
    with_leader(|task| task.folder)
}

pub fn set_folder(folder: Path) {
    with_leader(|task| task.folder = folder);
}

/// Who the running program may act as.
pub fn user() -> User {
    with_leader(|task| match task.has_root {
        true => User::ROOT,
        false => task.account,
    })
}

/// Who the running program works for, even if it has root.
pub fn account() -> User {
    with_leader(|task| task.account)
}

/// The same for any program, whether it has root, and its limits.
pub fn account_of(id: u64) -> Option<(User, bool, u32)> {
    let tasks = TASKS.lock();
    let mut all = tasks.iter().filter(|task| task.state != State::Free);
    let leader = all.find(|task| task.id == id)?.leader;
    let leader = &tasks[leader];
    Some((leader.account, leader.has_root, leader.limits))
}

/// Lets the running program work for someone.
pub fn set_account(account: User) {
    with_leader(|task| (task.account, task.has_root) = (account, false));
}

/// Gives root to the running program, or takes it away.
pub fn set_root(has_root: bool) {
    with_leader(|task| task.has_root = has_root);
}

/// What the running program may not do.
pub fn limits() -> u32 {
    with_leader(|task| task.limits)
}

pub fn clear_limits() {
    with_leader(|task| task.limits = 0);
}

/// How often the running program was refused root.
pub fn refusals() -> u8 {
    with_leader(|task| task.refusals)
}

/// Counts one for the running program, and for all that have started it and did not
/// come with the system. Those could send others to ask for them.
pub fn count_refusal() {
    let mut tasks = TASKS.lock();
    let mut place = tasks[current()].leader;
    let mut is_asker = true;
    for _ in 0..tasks.len() {
        let task = &mut tasks[place];
        let origin = task.program.as_ref().and_then(|program| program.origin);
        if is_asker || origin.is_some() {
            task.refusals = task.refusals.saturating_add(1);
        }
        is_asker = false;
        let parent = task.parent;
        let found = tasks
            .iter()
            .position(|task| Some(task.id) == parent && !matches!(task.state, State::Free));
        match found {
            Some(found) => place = tasks[found].leader,
            None => return,
        }
    }
}

/// The number of the task that is the kernel's prompt.
pub fn prompt_id() -> u64 {
    TASKS.lock()[0].id
}

/// Which file the running program came from, if it did not come with the system,
/// and who started it.
pub fn origin() -> (Option<Path>, Option<u64>) {
    with_leader(|task| {
        let program = task.program.as_ref();
        (program.and_then(|program| program.origin), task.parent)
    })
}

/// Does the running task get Control and C as a key? The kernel's own ones do.
pub fn takes_stop() -> bool {
    with_leader(|task| {
        task.program
            .as_ref()
            .is_none_or(|program| program.takes_stop)
    })
}

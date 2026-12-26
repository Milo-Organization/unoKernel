//! Lists the tasks for people.

use super::{State, TASKS, Task};
use crate::cpu::timer;
use crate::users::User;
use crate::util::text::Text;

/// What the `tasks` command shows.
#[derive(Clone, Copy)]
pub struct Description {
    pub id: u64,
    pub name: Text,
    pub is_program: bool,
    pub state: &'static str,
    pub has_ended: bool,
    /// Where it runs right now.
    pub processor: Option<usize>,
    /// How many there are, counting the first one.
    pub threads: usize,
    /// How long it has used a processor, in microseconds, and its memory in bytes.
    pub used: u64,
    pub memory: u64,
    pub account: User,
    pub has_root: bool,
}

/// Everything that is running, in the order that it started. This looks at one
/// task at a time, because all of them would need much room on the stack.
pub fn describe_all() -> impl Iterator<Item = Description> {
    let first = describe_next(None);
    core::iter::successors(first, |last| describe_next(Some(last.id)))
}

/// The task with the next higher number.
pub fn describe_next(after: Option<u64>) -> Option<Description> {
    let tasks = TASKS.lock();
    let is_next = |(place, task): &(usize, &Task)| {
        // Threads belong to the first one of their program.
        task.leader == *place
            && task.state != State::Free
            && after.is_none_or(|after| task.id > after)
    };
    let all = tasks.iter().enumerate().filter(is_next);
    let (place, task) = all.min_by_key(|(_, task)| task.id)?;
    let threads = tasks
        .iter()
        .filter(|other| other.leader == place && other.state != State::Free);
    // Those that run right now were not counted for a moment.
    let now = timer::ticks();
    let running = threads.clone().filter_map(|thread| match thread.state {
        State::Running { .. } => Some(now.saturating_sub(thread.since)),
        _ => None,
    });
    let program = task.program.as_ref();
    Some(Description {
        used: timer::microseconds_of(task.used + running.sum::<u64>()),
        memory: program.map_or(0, |program| program.space.own_memory()),
        account: task.account,
        has_root: task.has_root,
        threads: threads.count(),
        id: task.id,
        name: task.name,
        is_program: task.program.is_some(),
        has_ended: matches!(task.state, State::Ended(_)),
        state: match task.state {
            State::Free => return None,
            State::Ready => "ready",
            State::Running { .. } => "running",
            State::Waiting { .. } => "waiting",
            State::Ended(_) => "ended",
        },
        processor: match task.state {
            State::Running { processor } => Some(processor),
            _ => None,
        },
    })
}

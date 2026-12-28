//! Starts tasks: programs, their threads, and parts of the kernel.

use super::{Program, State, TASKS, Task, USED_PLACES, current, new_id};
use crate::FRAMES;
use crate::abi::Error;
use crate::cpu::context;
use crate::cpu::{self, processors};
use crate::storage::unofs::Path;
use crate::users::{User, limits};
use crate::util::text::Text;
use core::sync::atomic::Ordering;

/// Whether a new program has root.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Root {
    /// Only if whoever starts it has it.
    AsBefore,
    /// It gets it, but still works for the same user.
    Gets,
    /// It works for root, and not for the user.
    Is,
}

pub(super) fn add(
    name: Text,
    parent: Option<u64>,
    leader: Option<usize>,
    program: Option<Program>,
    root: Root,
    prepare: impl FnOnce(u64, Option<&Program>) -> u64,
) -> Result<u64, Error> {
    let own_limits = program.as_ref().map_or(0, |program| {
        limits::of(name.as_str(), program.origin.as_ref())
    });
    let mut tasks = TASKS.lock();
    let Some(place) = tasks.iter().position(|task| task.state == State::Free) else {
        drop(tasks);
        if let Some(program) = program {
            // SAFETY: it never ran.
            unsafe { program.space.free(&mut FRAMES.lock()) };
        }
        return Err(Error::TooManyTasks);
    };
    let id = new_id();
    let starter = &tasks[tasks[current()].leader];
    let (folder, account) = match root {
        Root::Is => (Path::TOP, User::ROOT),
        _ => (starter.folder, starter.account),
    };
    // Starting copies of itself does not let a program ask again.
    let refusals = starter.refusals;
    let limits = match root {
        Root::Is => own_limits,
        _ => starter.limits | own_limits,
    };
    let has_root = starter.has_root || root == Root::Gets;
    tasks[place] = Task {
        id,
        leader: leader.unwrap_or(place),
        name,
        state: State::Ready,
        parent,
        stack_pointer: prepare(cpu::task_stack_top(place), program.as_ref()),
        program,
        folder,
        account,
        has_root,
        refusals,
        limits,
        ..Task::FREE
    };
    USED_PLACES.fetch_max(place + 1, Ordering::Relaxed);
    drop(tasks);
    processors::wake_one();
    Ok(id)
}

/// Starts a task that is part of the kernel.
pub fn add_kernel_task(name: &str, entry: extern "sysv64" fn() -> !) -> Result<u64, Error> {
    let name = Text::new(name.chars());
    add(name, None, None, None, Root::AsBefore, |stack, _| {
        // SAFETY: this place is free, so nothing uses its stack.
        unsafe { context::prepare_kernel_task(stack, entry) }
    })
}

/// Starts a task that runs a program. Without a parent, nobody has to ask how it
/// ended.
///
/// It works for the same user as the task that adds it, unless `root` says something
/// else.
pub fn add_program(
    name: Text,
    parent: Option<u64>,
    program: Program,
    root: Root,
) -> Result<u64, Error> {
    add(name, parent, None, Some(program), root, |stack, program| {
        let program = program.expect("it was just passed in");
        // SAFETY: as above.
        unsafe { context::prepare_program(stack, program.entry, program.stack, program.argument) }
    })
}

/// Adds a thread to the running program. It starts at `entry` with its own stack,
/// and gets the argument.
pub fn add_thread(
    entry: u64,
    stack: u64,
    argument: u64,
    thread_pointer: u64,
) -> Result<u64, Error> {
    let (name, leader) = {
        let tasks = TASKS.lock();
        let leader = tasks[current()].leader;
        // It would be too late for this one to end with the others.
        if tasks[current()].stopping || tasks[leader].ending.is_some() {
            return Err(Error::Stopping);
        }
        (tasks[leader].name, leader)
    };
    let id = add(
        name,
        None,
        Some(leader),
        None,
        Root::AsBefore,
        |kernel_stack, _| {
            // SAFETY: this place is free, so nothing uses its stack.
            unsafe { context::prepare_program(kernel_stack, entry, stack, (argument, 0)) }
        },
    )?;
    // It cannot run before this task waits.
    if let Some(task) = TASKS.lock().iter_mut().find(|task| task.id == id) {
        task.thread_pointer = thread_pointer;
    }
    Ok(id)
}

/// Does the running program have more than one thread?
pub fn has_threads() -> bool {
    let tasks = TASKS.lock();
    let leader = tasks[current()].leader;
    let threads = tasks
        .iter()
        .filter(|task| task.leader == leader && task.state != State::Free);
    threads.count() > 1
}

/// Is this the first task of its program?
pub fn is_leader() -> bool {
    let place = current();
    TASKS.lock()[place].leader == place
}

//! Ends tasks, and waits for those that end.

use super::{
    FOCUS, State, TASKS, Task, Tasks, account, current, current_id, notify, switch_away,
    tasks_leader, user, wait_for, with_current,
};
use crate::abi::{Ending, Error};
use crate::cpu::paging;
use crate::users::User;
use crate::{FRAMES, cpu::MAX_TASKS};
use core::sync::atomic::Ordering;

/// Should the running task end?
pub fn is_stopping() -> bool {
    with_current(|task| task.stopping)
}

/// Ends the running thread, which must not be the first one of its program.
pub fn end_thread() -> ! {
    {
        let place = current();
        let task = &mut TASKS.lock()[place];
        assert_ne!(task.leader, place, "the program would go on without memory");
        // The stack stays in use a little longer, but no other task can take
        // this place before the switch.
        task.state = State::Free;
    }
    notify();
    switch_away();
    unreachable!("a thread that ended was continued")
}

/// Tells all programs that work for someone to end, except the running one.
pub fn stop_all_of(account: User) {
    let leader = tasks_leader();
    let mut tasks = TASKS.lock();
    for place in 0..MAX_TASKS {
        let task = &tasks[place];
        if place != leader && task.program.is_some() && task.account == account {
            stop_all(&mut tasks, place);
        }
    }
    drop(tasks);
    notify();
}

/// Tells every task of a program to end.
pub(super) fn stop_all(tasks: &mut Tasks, leader: usize) {
    for task in tasks.iter_mut() {
        if task.leader == leader && task.state != State::Free {
            task.stopping = true;
        }
    }
}

/// Ends the running program with all of its threads, or a task of the kernel.
pub fn finish(ending: Ending) -> ! {
    let place = current();
    let (leader, ending) = {
        let mut tasks = TASKS.lock();
        let leader = tasks[place].leader;
        // The first one decides.
        let ending = *tasks[leader].ending.get_or_insert(ending);
        stop_all(&mut tasks, leader);
        (leader, ending)
    };
    notify();
    if leader != place {
        end_thread();
    }
    // The threads need the memory until all of them are gone.
    let are_gone = || {
        let tasks = TASKS.lock();
        let mut others = tasks.iter().enumerate().filter(|&(i, _)| i != place);
        !others.any(|(_, task)| task.leader == place && task.state != State::Free)
    };
    while !wait_for(None, are_gone) {
        with_current(|task| task.stopping = false);
    }
    let id = current_id();
    crate::network::sockets::close_all(id);
    crate::process::sharing::detach_all(id);
    crate::console::log::leave_screen(id);
    // Tasks of the kernel have none.
    if let Some(program) = with_current(|task| task.program.take()) {
        paging::use_kernel_space();
        // SAFETY: nothing uses the address space any more.
        unsafe { program.space.free(&mut FRAMES.lock()) };
    }

    let mut tasks = TASKS.lock();
    let (id, parent) = {
        let task = &tasks[current()];
        (task.id, task.parent)
    };
    // Nobody will ask about the programs that this one started.
    for task in tasks.iter_mut().filter(|task| task.parent == Some(id)) {
        task.parent = None;
        if matches!(task.state, State::Ended(_)) {
            task.state = State::Free;
        }
    }
    // The stack stays in use a little longer, but no other task can take this
    // place before the switch.
    tasks[current()].state = match parent {
        Some(_) => State::Ended(ending),
        None => State::Free,
    };
    drop(tasks);
    notify();
    switch_away();
    unreachable!("a task that ended was continued")
}

/// Waits for a program that this task started. That one gets the keyboard for
/// this time, if this task had it.
pub fn wait_for_program(id: u64) -> Result<Ending, Error> {
    let ending = wait_for_program_or(id, || false)?;
    Ok(ending.expect("nothing else can end this"))
}

/// The same, but returns nothing as soon as something else is true. The program
/// goes on then.
pub fn wait_for_program_or(
    id: u64,
    mut something_else: impl FnMut() -> bool,
) -> Result<Option<Ending>, Error> {
    let me = current_id();
    // It is gone if another thread has asked already.
    let ending = || {
        let tasks = TASKS.lock();
        let task = tasks
            .iter()
            .find(|task| task.id == id && task.parent == Some(me) && task.state != State::Free)?;
        Some(match task.state {
            State::Ended(ending) => Some(ending),
            _ => None,
        })
    };
    let is_running = ending().ok_or(Error::NotFound)?.is_none();
    // Whatever this one draws would be in the way.
    if is_running && FOCUS.load(Ordering::Relaxed) == me {
        crate::console::log::leave_screen(me);
    }

    let pass_focus = |from, to| {
        let _ = FOCUS.compare_exchange(from, to, Ordering::Relaxed, Ordering::Relaxed);
        notify();
    };
    pass_focus(me, id);
    with_current(|task| task.waits_for = Some(id));
    let mut result = None;
    let mut is_interrupted = false;
    let is_over = wait_for(None, || {
        let ending = ending();
        result = ending.flatten();
        is_interrupted = something_else();
        ending.is_none() || result.is_some() || is_interrupted
    });
    with_current(|task| task.waits_for = None);
    pass_focus(id, me);

    if result.is_none() && is_interrupted {
        return Ok(None);
    }
    let result = result.ok_or(if is_over {
        Error::NotFound
    } else {
        Error::Stopping
    })?;
    let mut tasks = TASKS.lock();
    if let Some(task) = tasks.iter_mut().find(|task| task.id == id) {
        *task = Task::FREE;
    }
    Ok(Some(result))
}

/// Tells a program to end, if the running one may do that. Others of the same user
/// are fine, unless they have root or the screen.
pub fn stop_other(id: u64) -> Result<(), Error> {
    let me = current_id();
    let may_stop = {
        let (own_user, account) = (user(), account());
        let tasks = TASKS.lock();
        let mut tasks = tasks.iter().filter(|task| task.state != State::Free);
        let task = tasks.find(|task| task.id == id && task.program.is_some());
        let task = task.ok_or(Error::NotFound)?;
        let is_protected = task.has_root || FOCUS.load(Ordering::Relaxed) == id;
        own_user == User::ROOT
            || task.parent == Some(me)
            || task.account == account && !is_protected
    };
    if !may_stop {
        return Err(Error::NotAllowed);
    }
    stop(id, None)
}

/// Tells a program to end. With a parent, it has to be one that it started.
pub fn stop(id: u64, parent: Option<u64>) -> Result<(), Error> {
    let mut tasks = TASKS.lock();
    let place = tasks
        .iter()
        .position(|task| {
            task.id == id && task.program.is_some() && (parent.is_none() || task.parent == parent)
        })
        .ok_or(Error::NotFound)?;
    stop_all(&mut tasks, place);
    drop(tasks);
    notify();
    Ok(())
}

/// Has a program that this one started ended? It still has to be asked how.
pub fn has_ended(id: u64) -> Result<bool, Error> {
    let me = current_id();
    let tasks = TASKS.lock();
    let mut tasks = tasks.iter().filter(|task| task.state != State::Free);
    let task = tasks.find(|task| task.id == id && task.parent == Some(me));
    let task = task.ok_or(Error::NotFound)?;
    Ok(matches!(task.state, State::Ended(_)))
}

/// Tells the program that has the keyboard to end. Does nothing if that is part
/// of the kernel, or, unless this is by force, if the program handles that key.
pub fn stop_focused(by_force: bool) {
    let id = FOCUS.load(Ordering::Relaxed);
    let handles_it = TASKS.lock().iter().any(|task| {
        task.id == id
            && task
                .program
                .as_ref()
                .is_some_and(|program| program.wants_events || program.takes_stop)
    });
    if by_force || !handles_it {
        let _ = stop(id, None);
    }
}

/// Tells the program to end that uses a terminal right now. If the one that
/// has the terminal waits for another one there, that is the one. Fails if it
/// handles Control and C itself.
pub fn stop_in_terminal(terminal: u64, keeps_first: bool) -> Result<(), Error> {
    let id = {
        let tasks = TASKS.lock();
        let uses_it = |task: &&Task| {
            let program = task.program.as_ref();
            program.is_some_and(|program| program.terminal == Some(terminal))
        };
        let users = || tasks.iter().filter(uses_it);
        // The first one was there before all others.
        let first = users().map(|task| task.id).min().ok_or(Error::NotFound)?;
        let mut id = first;
        while let Some(next) = tasks
            .iter()
            .filter(|task| task.state != State::Free && tasks[task.leader].id == id)
            .find_map(|task| task.waits_for)
            .filter(|&next| next > id && users().any(|task| task.id == next))
        {
            id = next;
        }
        let takes_stop = users()
            .find(|task| task.id == id)
            .and_then(|task| task.program.as_ref())
            .is_some_and(|program| program.takes_stop);
        if (keeps_first && id == first) || takes_stop {
            return Err(Error::NotFound);
        }
        id
    };
    stop(id, None)
}

/// Does the running task get what is typed?
pub fn has_focus() -> bool {
    FOCUS.load(Ordering::Relaxed) == current_id()
}

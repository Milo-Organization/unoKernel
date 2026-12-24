//! Tasks: everything that takes turns on the CPU. Some belong to the kernel, and
//! the others each run a program.
//!
//! The timer can interrupt a program at any time to let another task run. The
//! kernel itself is never interrupted like that. Its tasks go on until they wait
//! for something, so a `SpinLock` has to be free again before that.

use crate::abi::{Ending, Error};
use crate::cpu::context::{self, VectorRegisters};
use crate::cpu::paging::{self, AddressSpace};
use crate::cpu::{self, interrupts, timer};
use crate::unofs::Path;
use crate::util::sync::SpinLock;
use crate::util::text::Text;
use crate::{FRAMES, cpu::MAX_TASKS};
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Nothing uses this place.
    Free,
    Ready,
    Waiting {
        /// The number of events when it began. A new one wakes the task.
        events: u64,
        until: Option<u64>,
    },
    /// Its parent has not asked yet how it went.
    Ended(Ending),
}

struct Task {
    id: u64,
    name: Text,
    state: State,
    /// Who started it and may wait for it.
    parent: Option<u64>,
    /// It should end as soon as it can.
    stopping: bool,
    stack_pointer: u64,
    program: Option<Program>,
    vectors: VectorRegisters,
    /// Where paths start that do not start at the top.
    folder: Path,
}

/// The memory of a program.
pub struct Program {
    pub space: AddressSpace,
    /// Where `allocate` puts the next pages.
    pub next_page: u64,
    pub entry: u64,
    pub stack: u64,
    /// The address and length of its argument.
    pub argument: (u64, u64),
}

impl Task {
    const FREE: Self = Self {
        id: 0,
        name: Text::EMPTY,
        state: State::Free,
        parent: None,
        stopping: false,
        stack_pointer: 0,
        program: None,
        vectors: VectorRegisters::new(),
        folder: Path::TOP,
    };

    fn can_run(&self) -> bool {
        match self.state {
            State::Ready => true,
            State::Waiting { events, until } => {
                self.stopping
                    || EVENTS.load(Ordering::Relaxed) != events
                    || until.is_some_and(|until| timer::milliseconds() >= until)
            }
            State::Free | State::Ended(_) => false,
        }
    }
}

static TASKS: SpinLock<[Task; MAX_TASKS]> = SpinLock::new([const { Task::FREE }; MAX_TASKS]);
/// The place in `TASKS` of the one that is running.
static CURRENT: AtomicUsize = AtomicUsize::new(0);
static LAST_ID: AtomicU64 = AtomicU64::new(0);
/// Grows whenever something happens that a task could be waiting for.
static EVENTS: AtomicU64 = AtomicU64::new(0);
/// The id of the task that gets what is typed.
static FOCUS: AtomicU64 = AtomicU64::new(0);

fn new_id() -> u64 {
    LAST_ID.fetch_add(1, Ordering::Relaxed) + 1
}

/// Makes the running code the first task.
///
/// # Safety
/// Must be called once, on the kernel stack, after `paging::init`.
pub unsafe fn init() {
    let mut tasks = TASKS.lock();
    let first = &mut tasks[0];
    first.id = new_id();
    first.name = Text::new("prompt".chars());
    first.state = State::Ready;
    FOCUS.store(first.id, Ordering::Relaxed);
    // SAFETY: the caller promises that everything is ready for this.
    unsafe { context::init() };
}

/// Lets waiting tasks check again whether they can go on. Interrupt handlers may
/// call this.
pub fn notify() {
    EVENTS.fetch_add(1, Ordering::Release);
}

/// Gives the CPU to the next task that can run, or lets it sleep until there is
/// one. That can also be the task that calls this.
fn switch_away() {
    context::without_interrupts(|| {
        let current = CURRENT.load(Ordering::Relaxed);
        let next = loop {
            let tasks = TASKS.lock();
            let places = (1..=MAX_TASKS).map(|i| (current + i) % MAX_TASKS);
            if let Some(next) = { places }.find(|&place| tasks[place].can_run()) {
                break next;
            }
            drop(tasks);
            // SAFETY: the kernel only runs tasks once interrupts work.
            unsafe { interrupts::sleep() };
        };

        let mut tasks = TASKS.lock();
        tasks[next].state = State::Ready;
        if next == current {
            return;
        }
        if tasks[current].program.is_some() {
            tasks[current].vectors.save();
        }
        let root = match &tasks[next].program {
            Some(program) => {
                tasks[next].vectors.load();
                program.space.root()
            }
            None => paging::kernel_root(),
        };
        let save = &raw mut tasks[current].stack_pointer;
        let load = tasks[next].stack_pointer;
        drop(tasks);
        CURRENT.store(next, Ordering::Relaxed);
        // SAFETY: the stack belongs to that task, and it was left behind by
        // `switch` or made by `add`. Every address space has the kernel in it.
        unsafe {
            context::use_kernel_stack(cpu::task_stack_top(next));
            context::switch(save, load, root);
        }
    });
}

/// Lets other tasks run, if any of them can.
pub fn give_way() {
    switch_away();
}

/// Waits for `done`, and returns whether that happened. It gives up at the time
/// `until`, or when the task should stop.
///
/// `done` is called again after every `notify`, and may not wait itself.
pub fn wait_for(until: Option<u64>, mut done: impl FnMut() -> bool) -> bool {
    loop {
        // Anything that happens after this ends the wait below at once.
        let events = EVENTS.load(Ordering::Acquire);
        if done() {
            return true;
        }
        if until.is_some_and(|until| timer::milliseconds() >= until) || is_stopping() {
            return false;
        }
        TASKS.lock()[CURRENT.load(Ordering::Relaxed)].state = State::Waiting { events, until };
        switch_away();
    }
}

/// Waits for some time, unless the task should stop.
pub fn sleep(milliseconds: u64) {
    let until = timer::milliseconds().saturating_add(milliseconds);
    wait_for(Some(until), || false);
}

/// Waits for a device that does not send interrupts. Returns whether `done` came
/// true in time. Unlike `wait_for`, this goes on if the task should stop,
/// because the device does too.
pub fn poll_for(milliseconds: u64, mut done: impl FnMut() -> bool) -> bool {
    let until = timer::milliseconds() + milliseconds;
    loop {
        if done() {
            return true;
        }
        if timer::milliseconds() > until {
            return false;
        }
        give_way();
        core::hint::spin_loop();
    }
}

fn with_current<R>(action: impl FnOnce(&mut Task) -> R) -> R {
    action(&mut TASKS.lock()[CURRENT.load(Ordering::Relaxed)])
}

pub fn current_id() -> u64 {
    with_current(|task| task.id)
}

pub fn current_name() -> Text {
    with_current(|task| task.name)
}

/// The folder that the running task is in.
pub fn folder() -> Path {
    with_current(|task| task.folder)
}

pub fn set_folder(folder: Path) {
    with_current(|task| task.folder = folder);
}

/// Should the running task end?
pub fn is_stopping() -> bool {
    with_current(|task| task.stopping)
}

/// Gives access to the memory of the running program.
pub fn with_program<R>(action: impl FnOnce(&mut Program) -> R) -> Result<R, Error> {
    with_current(|task| task.program.as_mut().map(action)).ok_or(Error::BadAddress)
}

fn add(
    name: Text,
    parent: Option<u64>,
    program: Option<Program>,
    prepare: impl FnOnce(u64, Option<&Program>) -> u64,
) -> Result<u64, (Error, Option<Program>)> {
    let mut tasks = TASKS.lock();
    let Some(place) = tasks.iter().position(|task| task.state == State::Free) else {
        return Err((Error::TooManyTasks, program));
    };
    let id = new_id();
    let folder = tasks[CURRENT.load(Ordering::Relaxed)].folder;
    tasks[place] = Task {
        id,
        name,
        state: State::Ready,
        parent,
        stack_pointer: prepare(cpu::task_stack_top(place), program.as_ref()),
        program,
        folder,
        ..Task::FREE
    };
    Ok(id)
}

/// Starts a task that is part of the kernel.
pub fn add_kernel_task(name: &str, entry: extern "sysv64" fn() -> !) -> Result<u64, Error> {
    add(Text::new(name.chars()), None, None, |stack, _| {
        // SAFETY: this place is free, so nothing uses its stack.
        unsafe { context::prepare_kernel_task(stack, entry) }
    })
    .map_err(|(error, _)| error)
}

/// Starts a task that runs a program. Without a parent, nobody has to ask how it
/// ended.
pub fn add_program(name: Text, parent: Option<u64>, program: Program) -> Result<u64, Error> {
    add(name, parent, Some(program), |stack, program| {
        let program = program.expect("it was just passed in");
        // SAFETY: as above.
        unsafe { context::prepare_program(stack, program.entry, program.stack, program.argument) }
    })
    .map_err(|(error, program)| {
        if let Some(program) = program {
            // SAFETY: it never ran.
            unsafe { program.space.free(&mut FRAMES.lock()) };
        }
        error
    })
}

/// Ends the running program.
pub fn finish(ending: Ending) -> ! {
    let program = with_current(|task| task.program.take()).expect("only programs end");
    paging::use_kernel_space();
    // SAFETY: nothing uses the address space any more.
    unsafe { program.space.free(&mut FRAMES.lock()) };

    let mut tasks = TASKS.lock();
    let (id, parent) = {
        let task = &tasks[CURRENT.load(Ordering::Relaxed)];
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
    tasks[CURRENT.load(Ordering::Relaxed)].state = match parent {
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
    let me = current_id();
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
    ending().ok_or(Error::NotFound)?;

    let pass_focus = |from, to| {
        let _ = FOCUS.compare_exchange(from, to, Ordering::Relaxed, Ordering::Relaxed);
        notify();
    };
    pass_focus(me, id);
    let mut result = None;
    wait_for(None, || {
        result = ending().flatten();
        result.is_some()
    });
    pass_focus(id, me);

    let result = result.ok_or(Error::Stopping)?;
    let mut tasks = TASKS.lock();
    if let Some(task) = tasks.iter_mut().find(|task| task.id == id) {
        *task = Task::FREE;
    }
    Ok(result)
}

/// Tells a program to end. With a parent, it has to be one that it started.
pub fn stop(id: u64, parent: Option<u64>) -> Result<(), Error> {
    let mut tasks = TASKS.lock();
    let task = tasks
        .iter_mut()
        .find(|task| task.id == id && task.program.is_some())
        .filter(|task| parent.is_none() || task.parent == parent)
        .ok_or(Error::NotFound)?;
    task.stopping = true;
    drop(tasks);
    notify();
    Ok(())
}

/// Tells the program that has the keyboard to end. Does nothing if that is part
/// of the kernel.
pub fn stop_focused() {
    let _ = stop(FOCUS.load(Ordering::Relaxed), None);
}

/// Does the running task get what is typed?
pub fn has_focus() -> bool {
    FOCUS.load(Ordering::Relaxed) == current_id()
}

/// What the `tasks` command shows.
#[derive(Clone, Copy)]
pub struct Description {
    pub id: u64,
    pub name: Text,
    pub is_program: bool,
    pub state: &'static str,
}

pub fn describe_all() -> [Option<Description>; MAX_TASKS] {
    let tasks = TASKS.lock();
    core::array::from_fn(|place| {
        let task = &tasks[place];
        Some(Description {
            id: task.id,
            name: task.name,
            is_program: task.program.is_some(),
            state: match task.state {
                State::Free => return None,
                State::Ready => "running",
                State::Waiting { .. } => "waiting",
                State::Ended(_) => "ended",
            },
        })
    })
}

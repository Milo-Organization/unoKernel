//! Tasks: everything that takes turns on the processors. Some belong to the
//! kernel, and the others each run a program.
//!
//! The timer can interrupt a program at any time to let another task run. The
//! kernel itself is never interrupted like that. Its tasks go on until they wait
//! for something, so a `SpinLock` has to be free again before that. Only one
//! processor runs the kernel at a time, so everything here can rely on that.

use crate::abi::{Ending, Error};
use crate::cpu::context::{self, VectorRegisters};
use crate::cpu::paging::{self, AddressSpace};
use crate::cpu::{self, interrupts, processors, timer};
use crate::unofs::Path;
use crate::util::sync::SpinLock;
use crate::util::text::Text;
use crate::{FRAMES, cpu::MAX_TASKS};
use core::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Nothing uses this place.
    Free,
    /// It could go on, but others are using the processors.
    Ready,
    Running {
        processor: usize,
    },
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

    /// Could a processor go on with it at the time `now`?
    fn can_run(&self, now: u64) -> bool {
        match self.state {
            State::Ready => true,
            State::Waiting { events, until } => {
                self.stopping
                    || EVENTS.load(Ordering::SeqCst) != events
                    || until.is_some_and(|until| now >= until)
            }
            State::Free | State::Running { .. } | State::Ended(_) => false,
        }
    }
}

static TASKS: SpinLock<[Task; MAX_TASKS]> = SpinLock::new([const { Task::FREE }; MAX_TASKS]);
/// Stands for the place in `TASKS` when a processor has nothing to do.
pub const NONE: usize = usize::MAX;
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
    first.state = State::Running { processor: 0 };
    FOCUS.store(first.id, Ordering::Relaxed);
    let processor = processors::this();
    processor.task.store(0, Ordering::Relaxed);
    // SAFETY: the caller promises that everything is ready for this. Nothing
    // has used the stack yet.
    unsafe {
        context::init(processor);
        let idle_stack = context::prepare_kernel_task(processors::idle_stack_top(0), idle);
        processor.idle_stack.store(idle_stack, Ordering::Relaxed);
    }
}

/// The place in `TASKS` of the task that this belongs to.
fn current() -> usize {
    processors::this().task.load(Ordering::Relaxed)
}

/// Lets waiting tasks check again whether they can go on. Interrupt handlers may
/// call this.
pub fn notify() {
    EVENTS.fetch_add(1, Ordering::SeqCst);
    processors::wake_one();
}

/// The next task that can run, if there is one, and whether there are more. They
/// take turns.
fn find_next(current: usize) -> (Option<usize>, bool) {
    let tasks = TASKS.lock();
    let now = timer::milliseconds();
    let first = if current == NONE { 0 } else { current + 1 };
    let mut ready = (0..MAX_TASKS)
        .map(|i| (first + i) % MAX_TASKS)
        .filter(|&place| tasks[place].can_run(now));
    (ready.next(), ready.next().is_some())
}

/// Goes on with the next task that can run, which can also be the one that calls
/// this. If there is none, the processor sleeps until something happens.
fn switch_away() {
    context::without_interrupts(|| {
        let current = current();
        let (next, has_more) = find_next(current);
        if has_more {
            processors::wake_one();
        }
        if next == Some(current) {
            set_running(current);
            // Nothing else has to run here, but others may be waiting for the
            // kernel.
            processors::share_kernel();
        } else {
            switch_to(next);
        }
    });
}

fn set_running(place: usize) {
    let processor = processors::index();
    TASKS.lock()[place].state = State::Running { processor };
}

/// Leaves the running task, or `idle`. This returns when a processor goes on
/// with that one, which can be a different processor.
fn switch_to(next: Option<usize>) {
    let processor = processors::this();
    let current = current();
    if let Some(next) = next {
        set_running(next);
    }
    let mut tasks = TASKS.lock();
    let save = match tasks.get_mut(current) {
        Some(task) => {
            if task.program.is_some() {
                task.vectors.save();
            }
            &raw mut task.stack_pointer
        }
        None => processor.idle_stack.as_ptr(),
    };
    let (load, stack, root) = match next {
        Some(next) => {
            let task = &tasks[next];
            let root = task.program.as_ref().map(|program| {
                task.vectors.load();
                program.space.root()
            });
            (task.stack_pointer, cpu::task_stack_top(next), root)
        }
        None => {
            let stack = processors::idle_stack_top(processors::index());
            (processor.idle_stack.load(Ordering::Relaxed), stack, None)
        }
    };
    drop(tasks);
    let place = next.unwrap_or(NONE);
    processor.task.store(place, Ordering::Relaxed);
    // SAFETY: the stack belongs to that task, and it was left behind by
    // `switch` or made by `add`. Every address space has the kernel in it. Until
    // this has left the old stack, no other processor can use that, because
    // this one still has the kernel for itself.
    unsafe {
        context::use_kernel_stack(stack);
        context::switch(save, load, root.unwrap_or_else(paging::kernel_root));
    }
}

/// What every processor does while there is nothing else to do. The one that
/// calls this has to run the kernel.
pub extern "sysv64" fn idle() -> ! {
    cpu::disable_interrupts();
    loop {
        processors::set_idle(true);
        let (next, has_more) = find_next(NONE);
        if next.is_some() {
            processors::set_idle(false);
            if has_more {
                processors::wake_one();
            }
            switch_to(next);
        } else {
            processors::leave_kernel();
            // SAFETY: tasks only run once interrupts work.
            unsafe { interrupts::sleep() };
            processors::enter_kernel();
        }
    }
}

/// Lets other tasks run, if any of them can.
pub fn give_way() {
    TASKS.lock()[current()].state = State::Ready;
    switch_away();
}

/// Waits for `done`, and returns whether that happened. It gives up at the time
/// `until`, or when the task should stop.
///
/// `done` is called again after every `notify`, and may not wait itself.
pub fn wait_for(until: Option<u64>, mut done: impl FnMut() -> bool) -> bool {
    loop {
        // Anything that happens after this ends the wait below at once.
        let events = EVENTS.load(Ordering::SeqCst);
        if done() {
            return true;
        }
        if until.is_some_and(|until| timer::milliseconds() >= until) || is_stopping() {
            return false;
        }
        TASKS.lock()[current()].state = State::Waiting { events, until };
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
    action(&mut TASKS.lock()[current()])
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
    let folder = tasks[current()].folder;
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
    drop(tasks);
    processors::wake_one();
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
    crate::network::sockets::close_all(current_id());
    let program = with_current(|task| task.program.take()).expect("only programs end");
    paging::use_kernel_space();
    // SAFETY: nothing uses the address space any more.
    unsafe { program.space.free(&mut FRAMES.lock()) };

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
    /// Where it runs right now.
    pub processor: Option<usize>,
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
    })
}

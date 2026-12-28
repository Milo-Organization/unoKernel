//! Tasks: everything that takes turns on the processors. Some belong to the
//! kernel, and the others each run a program.
//!
//! A program starts as one task, and can add threads: more tasks that share its
//! memory. All of them end together.
//!
//! The timer can interrupt a program at any time to let another task run. The
//! kernel itself is never interrupted like that. Its tasks go on until they wait
//! for something, so a `SpinLock` has to be free again before that. Only one
//! processor runs the kernel at a time, so everything here can rely on that.

mod about;
mod describe;
mod end;
mod start;
pub use about::{
    account, account_of, clear_limits, count_refusal, current_id, current_name, current_thread_id,
    folder, limits, origin, prompt_id, refusals, set_account, set_folder, set_root, takes_stop,
    user,
};
pub use describe::{describe_all, describe_next};
pub use end::{
    end_thread, finish, has_ended, has_focus, is_stopping, stop, stop_all_of, stop_focused,
    stop_in_terminal, stop_other, wait_for_program, wait_for_program_or,
};
pub use start::{Root, add_kernel_task, add_program, add_thread, has_threads, is_leader};

use crate::abi::{Ending, Error};
use crate::cpu::MAX_TASKS;
use crate::cpu::context::{self, VectorRegisters};
use crate::cpu::paging::{self, AddressSpace};
use crate::cpu::{self, interrupts, processors, timer};
use crate::power::rest;
use crate::storage::unofs::Path;
use crate::users::User;
use crate::util::sync::SpinLock;
use crate::util::text::Text;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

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
        /// The number of events when it began. A new one wakes the task. Without
        /// it, only `wake` does.
        events: Option<u64>,
        until: Option<u64>,
    },
    /// Its parent has not asked yet how it went.
    Ended(Ending),
}

struct Task {
    id: u64,
    /// The place of the first task of the same program. Tasks of the kernel lead
    /// themselves.
    leader: usize,
    name: Text,
    state: State,
    /// Who started it and may wait for it.
    parent: Option<u64>,
    /// It should end as soon as it can.
    stopping: bool,
    /// How the program ends, if one of its tasks has decided that already.
    ending: Option<Ending>,
    /// Where in physical memory the value is that it waits for, or zero.
    waits_on: u64,
    /// The program that it waits for.
    waits_for: Option<u64>,
    stack_pointer: u64,
    /// Only the first task of a program has this.
    program: Option<Program>,
    vectors: VectorRegisters,
    /// The start of the FS segment, where programs keep what each thread has for
    /// itself.
    thread_pointer: u64,
    /// Where paths start that do not start at the top.
    folder: Path,
    /// Who it works for.
    account: User,
    /// It may do everything, no matter who that is.
    has_root: bool,
    /// How often it asked for root and did not get it.
    refusals: u8,
    /// What it may not do, see `users::limits`.
    limits: u32,
    /// How many `timer::ticks` the program has used so far, with all of its threads.
    used: u64,
    /// When it started to run, if it does, or was counted last.
    since: u64,
}

/// The memory of a program.
pub struct Program {
    pub space: AddressSpace,
    /// No memory that the program could add is free below this address.
    pub first_free: u64,
    /// One of its threads is adding memory, and the others have to wait.
    pub is_growing: bool,
    pub entry: u64,
    pub stack: u64,
    /// The address and length of its argument.
    pub argument: (u64, u64),
    /// The channel that it uses instead of the screen and the keyboard.
    pub terminal: Option<u64>,
    /// Where the file with the letters is, once it has asked for that.
    pub letters: Option<u64>,
    /// It handles every key itself, including Control and C.
    pub wants_events: bool,
    /// It gets only Control and C itself.
    pub takes_stop: bool,
    /// The file that it came from. Programs that came with the system have none.
    pub origin: Option<Path>,
}

impl Task {
    const FREE: Self = Self {
        id: 0,
        leader: 0,
        name: Text::EMPTY,
        state: State::Free,
        parent: None,
        stopping: false,
        ending: None,
        waits_on: 0,
        waits_for: None,
        stack_pointer: 0,
        program: None,
        vectors: VectorRegisters::new(),
        thread_pointer: 0,
        folder: Path::TOP,
        account: User::ROOT,
        has_root: false,
        refusals: 0,
        limits: 0,
        used: 0,
        since: 0,
    };

    /// Could a processor go on with it at the time `now`?
    fn can_run(&self, now: u64) -> bool {
        match self.state {
            State::Ready => true,
            State::Waiting { events, until } => {
                self.stopping
                    || events.is_some_and(|events| EVENTS.load(Ordering::SeqCst) != events)
                    || until.is_some_and(|until| now >= until)
            }
            State::Free | State::Running { .. } | State::Ended(_) => false,
        }
    }
}

type Tasks = [Task; MAX_TASKS];

static TASKS: SpinLock<Tasks> = SpinLock::new([const { Task::FREE }; MAX_TASKS]);
/// Stands for the place in `TASKS` when a processor has nothing to do.
pub const NONE: usize = usize::MAX;
/// No task has a place from this one on. Looking at all of them would take longer.
static USED_PLACES: AtomicUsize = AtomicUsize::new(1);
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
    first.leader = 0;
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

fn is_program(tasks: &Tasks, place: usize) -> bool {
    tasks[tasks[place].leader].program.is_some()
}

/// What a processor could do next.
#[derive(Default)]
struct Next {
    task: Option<usize>,
    /// There are other tasks that can run.
    has_more: bool,
    /// When the next task wants to go on that waits now.
    until: Option<u64>,
}

/// Finds the next task that can run. They take turns.
fn find_next(current: usize) -> Next {
    let tasks = TASKS.lock();
    let now = timer::milliseconds();
    let is_resting = rest::is_resting();
    let count = USED_PLACES.load(Ordering::Relaxed);
    let first = if current == NONE { 0 } else { current + 1 };
    let mut next = Next::default();
    for place in (0..count).map(|i| (first + i) % count) {
        let task = &tasks[place];
        if matches!(task.state, State::Free) || is_resting && is_program(&tasks, place) {
            continue;
        }
        if task.can_run(now) {
            next.has_more = next.task.is_some();
            if next.has_more {
                break;
            }
            next.task = Some(place);
        } else if let State::Waiting {
            until: Some(until), ..
        } = task.state
        {
            next.until = Some(next.until.map_or(until, |other| other.min(until)));
        }
    }
    next
}

/// Goes on with the next task that can run, which can also be the one that calls
/// this. If there is none, the processor sleeps until something happens.
fn switch_away() {
    context::without_interrupts(|| {
        let current = current();
        let next = find_next(current);
        if next.has_more {
            processors::wake_one();
        }
        if next.task.is_some() {
            timer::set_alarm(next.until, false);
        }
        if next.task == Some(current) {
            count_time(&mut TASKS.lock(), current);
            set_running(current);
            // Nothing else has to run here, but others may be waiting for the
            // kernel.
            processors::share_kernel();
        } else {
            switch_to(next.task);
        }
    });
}

fn set_running(place: usize) {
    let processor = processors::index();
    let task = &mut TASKS.lock()[place];
    task.state = State::Running { processor };
    task.since = timer::ticks();
}

/// Counts the time that a task has run until now, for its program.
fn count_time(tasks: &mut Tasks, place: usize) {
    let now = timer::ticks();
    let passed = now.saturating_sub(tasks[place].since);
    tasks[place].since = now;
    let leader = tasks[place].leader;
    tasks[leader].used += passed;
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
    if current != NONE {
        count_time(&mut tasks, current);
    }
    let root_of = |tasks: &Tasks, place: usize| {
        let program = tasks[tasks[place].leader].program.as_ref();
        program.map(|program| program.space.root())
    };
    let save = if current == NONE {
        processor.idle_stack.as_ptr()
    } else {
        let is_program = root_of(&tasks, current).is_some();
        let task = &mut tasks[current];
        if is_program {
            task.vectors.save();
        }
        &raw mut task.stack_pointer
    };
    let (load, stack, root) = match next {
        Some(next) => {
            let root = root_of(&tasks, next);
            let task = &tasks[next];
            if root.is_some() {
                task.vectors.load();
                context::set_thread_pointer(task.thread_pointer);
            }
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
        let next = find_next(NONE);
        timer::set_alarm(next.until, next.task.is_none());
        if next.task.is_some() {
            processors::set_idle(false);
            if next.has_more {
                processors::wake_one();
            }
            switch_to(next.task);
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
        TASKS.lock()[current()].state = State::Waiting {
            events: Some(events),
            until,
        };
        switch_away();
    }
}

/// Waits until `wake` is called with the same place in physical memory. Returns
/// whether that happened, and gives up like `wait_for`.
///
/// Nothing else can run between looking at the memory there and calling this, as
/// long as the task does not wait in between.
pub fn wait_on(physical: u64, until: Option<u64>) -> bool {
    if is_stopping() {
        return false;
    }
    {
        let task = &mut TASKS.lock()[current()];
        task.waits_on = physical;
        task.state = State::Waiting {
            events: None,
            until,
        };
    }
    switch_away();
    // `wake` takes this out.
    with_current(|task| core::mem::take(&mut task.waits_on)) == 0
}

/// Wakes up to `count` tasks that wait for a place in memory, and returns how
/// many there were.
pub fn wake(physical: u64, count: u64) -> u64 {
    let mut woken = 0;
    let mut tasks = TASKS.lock();
    let waiting = tasks.iter_mut().filter(|task| {
        task.waits_on == physical && matches!(task.state, State::Waiting { events: None, .. })
    });
    for task in waiting.take(usize::try_from(count).unwrap_or(usize::MAX)) {
        task.waits_on = 0;
        task.state = State::Ready;
        woken += 1;
    }
    drop(tasks);
    for _ in 0..woken {
        processors::wake_one();
    }
    woken
}

/// Waits for some time, unless the task should stop.
pub fn sleep(milliseconds: u64) {
    let until = timer::milliseconds().saturating_add(milliseconds);
    wait_for(Some(until), || false);
}

/// The time, in milliseconds, of the next step for tasks that look after a device again
/// and again. They share these, so that a processor wakes up once for all of them.
pub fn next_step(milliseconds: u64) -> u64 {
    (timer::milliseconds() / milliseconds + 1) * milliseconds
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

/// The same for the first task of the running program. That one has everything
/// that its threads share.
fn with_leader<R>(action: impl FnOnce(&mut Task) -> R) -> R {
    let mut tasks = TASKS.lock();
    let leader = tasks[current()].leader;
    action(&mut tasks[leader])
}

pub fn is_running(id: u64) -> bool {
    let tasks = TASKS.lock();
    let mut tasks = tasks.iter().filter(|task| task.id == id);
    tasks.any(|task| !matches!(task.state, State::Free | State::Ended(_)))
}

fn tasks_leader() -> usize {
    TASKS.lock()[current()].leader
}

/// Chooses where the FS segment starts for the running thread.
pub fn set_thread_pointer(address: u64) {
    with_current(|task| task.thread_pointer = address);
    context::set_thread_pointer(address);
}

/// Gives access to the memory of the running program.
pub fn with_program<R>(action: impl FnOnce(&mut Program) -> R) -> Result<R, Error> {
    with_leader(|task| task.program.as_mut().map(action)).ok_or(Error::BadAddress)
}

/// Makes the other processors forget pages of the running program that are gone.
/// Until then, its threads there could still use them.
pub fn forget_pages() {
    let tasks = TASKS.lock();
    let leader = tasks[current()].leader;
    processors::forget_pages(|place| place != NONE && tasks[place].leader == leader);
}

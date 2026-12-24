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

use crate::abi::{Ending, Error};
use crate::cpu::context::{self, VectorRegisters};
use crate::cpu::paging::{self, AddressSpace};
use crate::cpu::{self, interrupts, processors, timer};
use crate::power::rest;
use crate::unofs::Path;
use crate::users::{User, limits};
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

/// The next task that can run, if there is one, and whether there are more. They
/// take turns.
fn find_next(current: usize) -> (Option<usize>, bool) {
    let tasks = TASKS.lock();
    let now = timer::milliseconds();
    let is_resting = rest::is_resting();
    let first = if current == NONE { 0 } else { current + 1 };
    let mut ready = (0..MAX_TASKS)
        .map(|i| (first + i) % MAX_TASKS)
        .filter(|&place| tasks[place].can_run(now) && !(is_resting && is_program(&tasks, place)));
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
            count_time(&mut TASKS.lock(), current);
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

/// The number of the running program, or of the running task of the kernel.
pub fn current_id() -> u64 {
    with_leader(|task| task.id)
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

pub fn is_running(id: u64) -> bool {
    let tasks = TASKS.lock();
    let mut tasks = tasks.iter().filter(|task| task.id == id);
    tasks.any(|task| !matches!(task.state, State::Free | State::Ended(_)))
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

fn tasks_leader() -> usize {
    TASKS.lock()[current()].leader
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

/// Chooses where the FS segment starts for the running thread.
pub fn set_thread_pointer(address: u64) {
    with_current(|task| task.thread_pointer = address);
    context::set_thread_pointer(address);
}

/// Should the running task end?
pub fn is_stopping() -> bool {
    with_current(|task| task.stopping)
}

/// Gives access to the memory of the running program.
pub fn with_program<R>(action: impl FnOnce(&mut Program) -> R) -> Result<R, Error> {
    with_leader(|task| task.program.as_mut().map(action)).ok_or(Error::BadAddress)
}

/// Does the running task get Control and C as a key? The kernel's own ones do.
pub fn takes_stop() -> bool {
    with_leader(|task| {
        task.program
            .as_ref()
            .is_none_or(|program| program.takes_stop)
    })
}

/// Makes the other processors forget pages of the running program that are gone.
/// Until then, its threads there could still use them.
pub fn forget_pages() {
    let tasks = TASKS.lock();
    let leader = tasks[current()].leader;
    processors::forget_pages(|place| place != NONE && tasks[place].leader == leader);
}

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

fn add(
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

/// Tells every task of a program to end.
fn stop_all(tasks: &mut Tasks, leader: usize) {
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
    super::sharing::detach_all(id);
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

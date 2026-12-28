//! Threads, and what they share.

use super::class::{Class, Method};
use super::errors::{self, throw};
use super::object::{self, NULL, Object};
use super::{Outcome, machine};
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use uno::{FOREVER, sync};

/// How many registers all calls of a thread can have together.
const MAIN_REGISTERS: usize = 512 * 1024;
const OTHER_REGISTERS: usize = 128 * 1024;
/// How deep code in here and code of the app can call each other.
const MAIN_NESTING: usize = 400;
const OTHER_NESTING: usize = 60;
const STACK: usize = 1 << 20;

/// Set when it is time to clean up the memory.
pub static WANTS_CLEANING: AtomicBool = AtomicBool::new(false);

/// Lets one thread at a time run code of the app, in the order in which they ask.
#[derive(Default)]
pub struct Lock {
    next: AtomicU32,
    current: AtomicU32,
}

impl Lock {
    pub fn take(&self) {
        let own = self.next.fetch_add(1, Ordering::Relaxed);
        loop {
            let current = self.current.load(Ordering::Acquire);
            if current == own {
                return;
            }
            let _ = sync::wait_on(&self.current, current, FOREVER);
        }
    }

    pub fn give(&self) {
        let next = self.current.fetch_add(1, Ordering::Release).wrapping_add(1);
        if self.next.load(Ordering::Relaxed) != next {
            sync::wake(&self.current, u64::MAX);
        }
    }

    fn is_wanted(&self) -> bool {
        let current = self.current.load(Ordering::Relaxed);
        self.next.load(Ordering::Relaxed) != current.wrapping_add(1)
    }
}

/// A call that has not returned yet.
pub struct Frame {
    pub method: &'static Method,
    /// Where its code is, whenever something else runs.
    pub pc: Cell<usize>,
    /// Where its registers start.
    pub base: usize,
    /// What it has locked, if the whole method does that.
    pub locked: Object,
}

impl Frame {
    pub fn short_method(&self) -> u32 {
        let address = self.method as *const Method as usize;
        object::shorten(address).expect("methods are near the objects")
    }
}

pub struct Thread {
    pub number: u32,
    /// The registers of all calls, one after the other.
    pub stack: Box<[Cell<u32>]>,
    /// How many of them are in use.
    pub top: Cell<usize>,
    pub frames: RefCell<Vec<Frame>>,
    /// Objects that code in here needs while it calls code of the app.
    pub held: RefCell<Vec<Object>>,
    /// The object that stands for the thread.
    pub object: Cell<Object>,
    pub is_interrupted: Cell<bool>,
    /// Changes when a sleeping thread has to look around.
    news: AtomicU32,
    pub nesting: Cell<usize>,
    most_nesting: usize,
}

/// What a method gets. Values of 64 bits take two places.
#[derive(Clone, Copy)]
pub struct Args<'a>(pub &'a [Cell<u32>]);

impl Args<'_> {
    pub fn int(self, place: usize) -> i32 {
        self.0[place].get() as i32
    }

    pub fn flag(self, place: usize) -> bool {
        self.int(place) != 0
    }

    pub fn object(self, place: usize) -> Object {
        Object(self.0[place].get())
    }

    pub fn long(self, place: usize) -> i64 {
        (u64::from(self.0[place].get()) | u64::from(self.0[place + 1].get()) << 32) as i64
    }

    pub fn float(self, place: usize) -> f32 {
        f32::from_bits(self.0[place].get())
    }

    pub fn double(self, place: usize) -> f64 {
        f64::from_bits(self.long(place) as u64)
    }
}

/// Lets one thread at a time use an object.
#[derive(Default)]
pub struct Monitor {
    owner: u32,
    times: u32,
    /// Threads that want to have it.
    wanting: u32,
    /// Threads that wait for news about the object, in order.
    waiting: Vec<u32>,
}

impl Thread {
    pub fn new(is_main: bool) -> Rc<Self> {
        let machine = machine();
        let number = machine.last_thread.get() + 1;
        machine.last_thread.set(number);
        let registers = if is_main {
            MAIN_REGISTERS
        } else {
            OTHER_REGISTERS
        };
        let thread = Rc::new(Self {
            number,
            stack: alloc::vec![Cell::new(0); registers].into_boxed_slice(),
            top: Cell::new(0),
            frames: RefCell::default(),
            held: RefCell::default(),
            object: Cell::new(NULL),
            is_interrupted: Cell::new(false),
            news: AtomicU32::new(0),
            nesting: Cell::new(0),
            most_nesting: if is_main { MAIN_NESTING } else { OTHER_NESTING },
        });
        machine.threads.borrow_mut().push(thread.clone());
        thread
    }

    /// Runs `run` of a thread object in a new thread.
    pub fn start(&self, object: Object) -> Outcome<()> {
        struct Start(Rc<Thread>);
        // SAFETY: the new thread only uses it with the lock, as everyone does. So its
        // count of owners never changes in two threads at once.
        unsafe impl Send for Start {}

        let thread = Self::new(false);
        thread.object.set(object);
        let start = Start(thread.clone());
        let started = uno::threads::start_with_stack(STACK, move || {
            let start = start;
            machine().lock.take();
            start.0.run_all();
            drop(start);
            machine().lock.give();
        });
        if started.is_err() {
            thread.leave();
            let message = "there can be no more threads";
            return throw(self, "java/lang/OutOfMemoryError", message);
        }
        Ok(())
    }

    fn run_all(&self) {
        let object = self.object.get();
        let method = object.class().find_method("runAll", "()V");
        if let Some(method) = method
            && let Err(thrown) = self.call(method, &[object.0])
        {
            uno::println!("{}", errors::describe(thrown.0));
        }
        self.leave();
    }

    fn leave(&self) {
        let mut threads = machine().threads.borrow_mut();
        threads.retain(|thread| thread.number != self.number);
    }

    /// The thread that an object stands for, while it runs.
    pub fn by_object(object: Object) -> Option<Rc<Self>> {
        let threads = machine().threads.borrow();
        threads
            .iter()
            .find(|thread| thread.object.get() == object)
            .cloned()
    }

    fn by_number(number: u32) -> Option<Rc<Self>> {
        let threads = machine().threads.borrow();
        threads
            .iter()
            .find(|thread| thread.number == number)
            .cloned()
    }

    /// Lets other threads run while this one does something that takes time. That must
    /// not use any objects.
    pub fn waiting<T>(&self, action: impl FnOnce() -> T) -> T {
        let lock = &machine().lock;
        lock.give();
        let result = action();
        lock.take();
        result
    }

    /// What every thread does now and then.
    pub fn look_around(&self) {
        if WANTS_CLEANING.load(Ordering::Relaxed) {
            WANTS_CLEANING.store(false, Ordering::Relaxed);
            machine().clean();
        }
        let lock = &machine().lock;
        if lock.is_wanted() {
            lock.give();
            lock.take();
        }
    }

    /// Cleans up at once if there is no room for so many bytes. Only the loop that goes
    /// through the instructions calls this, where all objects are in registers.
    pub fn make_room(&self, size: usize) {
        let is_full = machine().heap.borrow().is_full(size);
        if is_full {
            machine().clean();
        }
    }

    pub fn can_nest(&self) -> bool {
        self.nesting.get() < self.most_nesting
    }

    /// Wakes the thread, if it sleeps.
    fn tell(&self) {
        self.news.fetch_add(1, Ordering::Release);
        sync::wake(&self.news, 1);
    }

    pub fn interrupt(&self) {
        self.is_interrupted.set(true);
        self.tell();
    }

    /// Sleeps until `is_done` or the time is over. Returns whether it is done.
    fn sleep_until(&self, end: u64, mut is_done: impl FnMut() -> bool) -> bool {
        loop {
            if is_done() {
                return true;
            }
            let now = uno::uptime();
            if now >= end {
                return false;
            }
            let news = self.news.load(Ordering::Acquire);
            let time = if end == FOREVER { FOREVER } else { end - now };
            self.waiting(|| {
                let _ = sync::wait_on(&self.news, news, time);
            });
        }
    }

    fn interrupted<T>(&self) -> Outcome<T> {
        self.is_interrupted.set(false);
        throw(self, "java/lang/InterruptedException", "")
    }

    /// Sleeps for a time, unless someone interrupts it.
    pub fn sleep(&self, milliseconds: u64) -> Outcome<()> {
        let end = uno::uptime().saturating_add(milliseconds);
        if self.sleep_until(end, || self.is_interrupted.get()) {
            return self.interrupted();
        }
        Ok(())
    }

    /// Waits until this thread has an object for itself.
    pub fn enter(&self, object: Object) {
        let monitors = &machine().monitors;
        let mut is_asking = false;
        self.sleep_until(FOREVER, || {
            let mut monitors = monitors.borrow_mut();
            let monitor = monitors.entry(object).or_default();
            if monitor.times != 0 && monitor.owner != self.number {
                monitor.wanting += u32::from(!is_asking);
                is_asking = true;
                return false;
            }
            monitor.owner = self.number;
            monitor.times += 1;
            monitor.wanting -= u32::from(is_asking);
            true
        });
    }

    pub fn exit(&self, object: Object) -> Outcome<()> {
        let mut monitors = machine().monitors.borrow_mut();
        let monitor = monitors.get_mut(&object);
        let Some(monitor) = monitor.filter(|own| own.times > 0 && own.owner == self.number) else {
            drop(monitors);
            let message = "the thread does not have the object";
            return throw(self, "java/lang/IllegalMonitorStateException", message);
        };
        monitor.times -= 1;
        if monitor.times == 0 {
            if monitor.wanting > 0 {
                drop(monitors);
                wake_all();
            } else if monitor.waiting.is_empty() {
                monitors.remove(&object);
            }
        }
        Ok(())
    }

    /// Gives an object away until another thread has news about it.
    pub fn wait_for(&self, object: Object, milliseconds: u64) -> Outcome<()> {
        let end = uno::uptime().saturating_add(milliseconds);
        let monitors = &machine().monitors;
        let times = {
            let mut monitors = monitors.borrow_mut();
            let monitor = monitors.get_mut(&object);
            monitor
                .filter(|own| own.times > 0 && own.owner == self.number)
                .map(|monitor| {
                    monitor.waiting.push(self.number);
                    core::mem::replace(&mut monitor.times, 0)
                })
        };
        let Some(times) = times else {
            // This throws the right error.
            return self.exit(object);
        };
        wake_all();
        let is_waiting = || {
            let monitors = monitors.borrow();
            let monitor = monitors.get(&object);
            monitor.is_some_and(|monitor| monitor.waiting.contains(&self.number))
        };
        self.sleep_until(end, || self.is_interrupted.get() || !is_waiting());
        self.enter(object);
        let mut monitors = monitors.borrow_mut();
        let monitor = monitors.get_mut(&object).expect("this thread has it");
        monitor.times = times;
        monitor.waiting.retain(|&number| number != self.number);
        drop(monitors);
        if self.is_interrupted.get() {
            return self.interrupted();
        }
        Ok(())
    }

    /// Tells threads in `wait_for` that there are news.
    pub fn notify(&self, object: Object, is_all: bool) -> Outcome<()> {
        let mut monitors = machine().monitors.borrow_mut();
        let monitor = monitors.get_mut(&object);
        let Some(monitor) = monitor.filter(|own| own.times > 0 && own.owner == self.number) else {
            drop(monitors);
            return self.exit(object);
        };
        let count = if is_all { monitor.waiting.len() } else { 1 };
        let count = count.min(monitor.waiting.len());
        let told: Vec<u32> = monitor.waiting.drain(..count).collect();
        drop(monitors);
        let threads = told.into_iter().filter_map(Self::by_number);
        threads.for_each(|thread| thread.tell());
        Ok(())
    }

    pub fn has(&self, object: Object) -> bool {
        let monitors = machine().monitors.borrow();
        let monitor = monitors.get(&object);
        monitor.is_some_and(|own| own.times > 0 && own.owner == self.number)
    }

    pub fn new_object(&self, class: &'static Class) -> Outcome<Object> {
        self.taken(|| machine().heap.borrow_mut().object(class))
    }

    pub fn make_array(&self, class: &'static Class, length: usize) -> Outcome<Object> {
        self.taken(|| machine().heap.borrow_mut().array(class, length))
    }

    /// Makes an array of a type such as "[I".
    pub fn new_array(&self, class: &str, length: usize) -> Outcome<Object> {
        self.make_array(machine().class(self, class)?, length)
    }

    fn taken(&self, make: impl Fn() -> Option<Object>) -> Outcome<Object> {
        let object = make().ok_or_else(|| errors::out_of_memory(self))?;
        let heap = machine().heap.borrow();
        if heap.new > heap.limit {
            WANTS_CLEANING.store(true, Ordering::Relaxed);
        }
        Ok(object)
    }

    /// Keeps an object while something here calls code of the app.
    pub fn holding<T>(&self, object: Object, action: impl FnOnce() -> T) -> T {
        self.held.borrow_mut().push(object);
        let result = action();
        self.held.borrow_mut().pop();
        result
    }
}

/// Lets every thread look whether it can go on.
fn wake_all() {
    machine()
        .threads
        .borrow()
        .iter()
        .for_each(|thread| thread.tell());
}

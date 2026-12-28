//! Runs the code of an app.
//!
//! `object` and `heap` have its objects, `class` and `load` its classes. `threads`
//! has everything about threads, and `run` goes through the instructions. `errors`
//! throws, and `text` turns texts into objects and back.
//!
//! Only the thread that has the lock runs code of the app or uses anything here. A
//! thread gives the lock away while it waits for something, and after some time.

pub mod class;
pub mod errors;
pub mod heap;
pub mod load;
pub mod object;
pub mod run;
pub mod text;
pub mod threads;

use crate::natives::{Packages, Screen};
use crate::package::dex::{ClassEntry, Dex};
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use class::{Class, Field, Method};
use core::cell::{Cell, OnceCell, RefCell};
use heap::Heap;
use object::Object;
use threads::{Args, Lock, Monitor, Thread};

/// An error that code of the app can catch.
#[derive(Clone, Copy, Debug)]
pub struct Thrown(pub Object);

pub type Outcome<T = u64> = Result<T, Thrown>;

/// A method that is written in here.
pub type Native = fn(&Thread, Args) -> Outcome;

/// A file with code, and what its numbers stand for as far as that is known.
pub struct Image {
    pub dex: Dex,
    types: Vec<Cell<Option<&'static Class>>>,
    fields: Vec<Cell<Option<&'static Field>>>,
    methods: Vec<Cell<Option<&'static Method>>>,
    texts: Vec<Cell<Object>>,
}

impl Image {
    pub fn leak(dex: Dex) -> &'static Self {
        fn empty<T: Clone>(count: usize, value: T) -> Vec<T> {
            alloc::vec![value; count]
        }
        Box::leak(Box::new(Self {
            types: empty(dex.type_count(), Cell::new(None)),
            fields: empty(dex.field_count(), Cell::new(None)),
            methods: empty(dex.method_count(), Cell::new(None)),
            texts: empty(dex.text_count(), Cell::new(Object(0))),
            dex,
        }))
    }
}

/// Classes that the machine itself needs.
pub struct Known {
    pub object: &'static Class,
    pub text: &'static Class,
    pub class: &'static Class,
    pub throwable: &'static Class,
    pub letters: &'static Class,
}

#[derive(Default)]
pub struct Machine {
    pub lock: Lock,
    pub heap: RefCell<Heap>,
    pub known: OnceCell<Known>,
    /// Where each class is that the files have.
    index: RefCell<BTreeMap<String, (&'static Image, Rc<ClassEntry>)>>,
    /// The classes that were needed so far.
    classes: RefCell<BTreeMap<&'static str, &'static Class>>,
    images: RefCell<Vec<&'static Image>>,
    names: RefCell<BTreeSet<&'static str>>,
    /// Texts that are the same object wherever code names them.
    texts: RefCell<BTreeMap<Vec<u16>, Object>>,
    threads: RefCell<Vec<Rc<Thread>>>,
    last_thread: Cell<u32>,
    monitors: RefCell<BTreeMap<Object, Monitor>>,
    /// The files of the system and of the app, which has everything but the code.
    pub packages: Packages,
    pub screen: Screen,
    /// Objects that have to stay for other reasons.
    pub kept: RefCell<Vec<Object>>,
}

struct Place(OnceCell<Machine>);

// SAFETY: the main thread makes the machine before there are others. After that, only
// the thread that has the lock uses what is in it, apart from the lock itself.
unsafe impl Sync for Place {}

static MACHINE: Place = Place(OnceCell::new());

pub fn machine() -> &'static Machine {
    MACHINE.0.get_or_init(Machine::default)
}

impl Machine {
    pub fn known(&self) -> &Known {
        self.known.get().expect("the basic classes come first")
    }

    /// The same text at the same address each time.
    pub fn name(&self, name: &str) -> &'static str {
        let mut names = self.names.borrow_mut();
        if let Some(name) = names.get(name) {
            return name;
        }
        let name: &'static str = Box::leak(name.into());
        names.insert(name);
        name
    }

    /// Frees all objects that nothing can reach.
    pub fn clean(&self) {
        self.heap.borrow_mut().clean(|heap, marker| {
            for thread in self.threads.borrow().iter() {
                if let Some(object) = thread.object.get().some() {
                    marker.mark(object);
                }
                let used = &thread.stack[..thread.top.get()];
                let objects = used.iter().filter_map(|register| heap.find(register.get()));
                objects.for_each(|object| marker.mark(object));
                thread
                    .held
                    .borrow()
                    .iter()
                    .for_each(|&held| marker.mark(held));
            }
            for class in self.classes.borrow().values() {
                marker.mark(class.object.get());
                for field in class.fields.iter().filter(|field| field.is_static()) {
                    if field.is_reference() {
                        marker.mark(Object(field.value.get() as u32));
                    }
                }
            }
            self.texts
                .borrow()
                .values()
                .for_each(|&text| marker.mark(text));
            self.kept
                .borrow()
                .iter()
                .for_each(|&kept| marker.mark(kept));
            self.monitors
                .borrow()
                .keys()
                .for_each(|&object| marker.mark(object));
        });
    }
}

//! Everything that a program can work with.

use super::big::Big;
use super::dict::{Dict, SharedDict};
use super::text::Text;
use crate::modules::files::OpenFile;
use crate::reading::code::Code;
use crate::running::machine::Machine;
use crate::running::run::Frame;
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::any::Any;
use core::cell::{Cell, RefCell, UnsafeCell};

#[derive(Clone)]
pub enum Value {
    /// Nothing at all. Programs never see this.
    Missing,
    None,
    NotImplemented,
    Dots,
    Bool(bool),
    Int(i64),
    Big(Rc<Big>),
    Float(f64),
    Text(Rc<Text>),
    Bytes(Rc<Vec<u8>>),
    List(Rc<List>),
    Tuple(Rc<Vec<Value>>),
    Dict(SharedDict),
    Set(Rc<Set>),
    Range(Rc<Range>),
    Slice(Rc<[Value; 3]>),
    View(Rc<View>),
    Iterator(Rc<Walk>),
    Generator(Rc<Generator>),
    Function(Rc<Function>),
    Native(Rc<Native>),
    Method(Rc<Method>),
    Class(Rc<Class>),
    Instance(Rc<Instance>),
    Module(Rc<Module>),
    /// Something in a class that is not a usual method.
    Wrapper(Rc<Wrapper>),
    Super(Rc<Super>),
    File(Rc<OpenFile>),
    /// Something that only a module of ours knows.
    Opaque(Rc<dyn Any>),
}

/// An exception is a value like others.
pub type Outcome<T = Value> = Result<T, Value>;

impl core::fmt::Debug for Value {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        formatter.write_str("value")
    }
}

pub struct List(pub RefCell<Vec<Value>>);

pub struct Set {
    pub items: RefCell<Dict>,
    pub is_frozen: bool,
}

#[derive(Clone, Copy)]
pub struct Range {
    pub start: i64,
    pub end: i64,
    pub step: i64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
    Keys,
    Values,
    Items,
}

/// What `keys()`, `values()` and `items()` return.
pub struct View {
    pub dict: SharedDict,
    pub kind: ViewKind,
}

pub type Steps = Box<dyn FnMut(&Machine) -> Outcome<Option<Value>>>;

pub enum Source {
    Range { next: i64, step: i64, left: u64 },
    List(Rc<List>, usize),
    Tuple(Rc<Vec<Value>>, usize),
    Steps(Steps),
    Done,
}

pub struct Walk {
    pub name: &'static str,
    pub source: RefCell<Source>,
}

pub struct Generator {
    pub name: Rc<Text>,
    /// It is not there while it runs, and when it is done.
    pub frame: RefCell<Option<Box<Frame>>>,
    pub is_running: Cell<bool>,
    pub has_started: Cell<bool>,
}

pub type SharedCell = Rc<RefCell<Value>>;

pub struct Function {
    pub code: Rc<Code>,
    pub globals: SharedDict,
    pub defaults: RefCell<Rc<Vec<Value>>>,
    pub named_defaults: SharedDict,
    pub cells: Vec<SharedCell>,
    /// What programs have attached to it.
    pub fields: SharedDict,
}

/// The arguments of a call.
#[derive(Clone, Default)]
pub struct Given {
    pub list: Vec<Value>,
    pub named: Vec<(Rc<Text>, Value)>,
}

type Closure = dyn Fn(&Machine, Given) -> Outcome;

pub enum Run {
    Plain(fn(&Machine, Given) -> Outcome),
    Closure(Box<Closure>),
}

/// A function that is not written in Python.
pub struct Native {
    pub name: &'static str,
    pub run: Run,
    pub takes: Takes,
}

/// What a native function gets as its first argument when it is in a class.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    Arguments,
    Object,
    /// The value that is built in, also if a class extends it.
    Inner,
}

pub struct Method {
    pub object: Value,
    pub function: Value,
}

pub type Make = fn(&Machine, &Rc<Class>, Given) -> Outcome;

pub struct Class {
    pub name: Rc<Text>,
    pub full_name: Rc<Text>,
    pub bases: Vec<Rc<Class>>,
    /// All classes to look in after this one, in order.
    pub order: Vec<Rc<Class>>,
    pub fields: SharedDict,
    /// The class of this class, if that is not `type`.
    pub meta: Option<Rc<Class>>,
    /// Makes one of the values that are built in.
    pub make: Option<Make>,
    pub is_built_in: bool,
    /// Whether instances have a function of their own for every attribute.
    pub has_get_attribute: bool,
    /// Instances only take the names in `__slots__`.
    pub has_slots: bool,
}

/// One step on the way to where an exception came from.
#[derive(Clone)]
pub struct Trace {
    pub file: Rc<str>,
    pub line: u32,
    pub name: Rc<Text>,
}

pub struct Instance {
    pub class: RefCell<Rc<Class>>,
    pub fields: SharedDict,
    /// The value that it extends, if its class comes from a built-in one.
    pub inner: RefCell<Value>,
    pub trace: RefCell<Vec<Trace>>,
}

pub struct Module {
    pub name: Rc<Text>,
    pub fields: SharedDict,
}

pub enum Wrapper {
    Static(Value),
    ForClass(Value),
    Property {
        get: Value,
        set: Value,
        delete: Value,
        documentation: Value,
    },
}

pub struct Super {
    /// Looking starts after this one.
    pub class: Rc<Class>,
    pub object: Value,
}

impl Value {
    pub fn text(text: impl Into<Text>) -> Self {
        Self::Text(Rc::new(text.into()))
    }

    pub fn bytes(bytes: Vec<u8>) -> Self {
        Self::Bytes(Rc::new(bytes))
    }

    pub fn list(items: Vec<Value>) -> Self {
        Self::List(Rc::new(List(RefCell::new(items))))
    }

    pub fn tuple(items: Vec<Value>) -> Self {
        Self::Tuple(Rc::new(items))
    }

    pub fn dict(dict: Dict) -> Self {
        Self::Dict(dict.shared())
    }

    pub fn set(items: Dict, is_frozen: bool) -> Self {
        Self::Set(Rc::new(Set {
            items: RefCell::new(items),
            is_frozen,
        }))
    }

    pub fn iterator(name: &'static str, source: Source) -> Self {
        Self::Iterator(Rc::new(Walk {
            name,
            source: RefCell::new(source),
        }))
    }

    pub fn steps(
        name: &'static str,
        steps: impl FnMut(&Machine) -> Outcome<Option<Value>> + 'static,
    ) -> Self {
        Self::iterator(name, Source::Steps(Box::new(steps)))
    }

    pub fn native(name: &'static str, run: fn(&Machine, Given) -> Outcome, takes: Takes) -> Self {
        Self::Native(Rc::new(Native {
            name,
            run: Run::Plain(run),
            takes,
        }))
    }

    pub fn closure(name: &'static str, run: impl Fn(&Machine, Given) -> Outcome + 'static) -> Self {
        Self::Native(Rc::new(Native {
            name,
            run: Run::Closure(Box::new(run)),
            takes: Takes::Arguments,
        }))
    }

    pub fn method(object: Value, function: Value) -> Self {
        Self::Method(Rc::new(Method { object, function }))
    }

    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Missing)
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    /// `None` for something that is not there.
    pub fn or_none(self) -> Self {
        if self.is_missing() { Self::None } else { self }
    }

    /// Whether both are the very same thing.
    pub fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Missing, Self::Missing)
            | (Self::None, Self::None)
            | (Self::NotImplemented, Self::NotImplemented)
            | (Self::Dots, Self::Dots) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a.to_bits() == b.to_bits(),
            (Self::Big(a), Self::Big(b)) => Rc::ptr_eq(a, b),
            // Short texts are often the same one.
            (Self::Text(a), Self::Text(b)) => Rc::ptr_eq(a, b) || (a.count() < 2 && a == b),
            (Self::Tuple(a), Self::Tuple(b)) => Rc::ptr_eq(a, b) || (a.is_empty() && b.is_empty()),
            _ => self.address().is_some() && self.address() == other.address(),
        }
    }

    /// Where it is in memory, for things that are not only numbers.
    pub fn address(&self) -> Option<usize> {
        fn of<T: ?Sized>(value: &Rc<T>) -> usize {
            Rc::as_ptr(value).cast::<u8>() as usize
        }
        Some(match self {
            Self::Big(value) => of(value),
            Self::Text(value) => of(value),
            Self::Bytes(value) => of(value),
            Self::List(value) => of(value),
            Self::Tuple(value) => of(value),
            Self::Dict(value) => of(value),
            Self::Set(value) => of(value),
            Self::Range(value) => of(value),
            Self::Slice(value) => of(value),
            Self::View(value) => of(value),
            Self::Iterator(value) => of(value),
            Self::Generator(value) => of(value),
            Self::Function(value) => of(value),
            Self::Native(value) => of(value),
            Self::Method(value) => of(value),
            Self::Class(value) => of(value),
            Self::Instance(value) => of(value),
            Self::Module(value) => of(value),
            Self::Wrapper(value) => of(value),
            Self::Super(value) => of(value),
            Self::File(value) => of(value),
            Self::Opaque(value) => of(value),
            _ => return None,
        })
    }

    /// Whether two keys of a dictionary are equal, if that is easy to say.
    pub fn is_same(&self, other: &Self) -> Option<bool> {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => Some(Rc::ptr_eq(a, b) || a == b),
            (Self::Int(a), Self::Int(b)) => Some(a == b),
            (Self::Text(_), Self::Int(_)) | (Self::Int(_), Self::Text(_)) => Some(false),
            _ if self.is(other) => Some(true),
            _ => None,
        }
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<usize> for Value {
    fn from(value: usize) -> Self {
        Self::Int(value as i64)
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::text(text)
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::text(text)
    }
}

impl Range {
    pub fn len(&self) -> u64 {
        let (start, end, step) = (
            i128::from(self.start),
            i128::from(self.end),
            i128::from(self.step),
        );
        let distance = if step > 0 { end - start } else { start - end };
        if distance <= 0 {
            return 0;
        }
        let step = step.abs();
        ((distance + step - 1) / step) as u64
    }

    pub fn at(&self, place: u64) -> i64 {
        self.start
            .wrapping_add(self.step.wrapping_mul(place as i64))
    }
}

impl Class {
    /// This class, and then all others to look in.
    pub fn all(self: &Rc<Self>) -> impl Iterator<Item = &Rc<Self>> {
        core::iter::once(self).chain(&self.order)
    }

    /// Looks for something in this class and the ones that it is made from.
    pub fn find(self: &Rc<Self>, name: &Rc<Text>) -> Option<Value> {
        self.all()
            .find_map(|class| class.fields.borrow().text(name).cloned())
    }

    /// Only in classes that someone has written in Python.
    pub fn find_own(self: &Rc<Self>, name: &Rc<Text>) -> Option<Value> {
        self.all()
            .filter(|class| !class.is_built_in)
            .find_map(|class| class.fields.borrow().text(name).cloned())
    }

    pub fn comes_from(self: &Rc<Self>, other: &Rc<Self>) -> bool {
        self.all().any(|class| Rc::ptr_eq(class, other))
    }

    /// The built-in class that it is made from. At the end, that is `object`.
    pub fn built_in(self: &Rc<Self>) -> &Rc<Self> {
        let mut all = self.all();
        all.find(|class| class.make.is_some()).unwrap_or(self)
    }
}

/// Things whose memory gets freed a bit later. Freeing a long chain of them one inside
/// of the other would need too much of the stack.
struct Later {
    depth: Cell<usize>,
    things: UnsafeCell<Vec<Value>>,
}

// SAFETY: only one thread works with values.
unsafe impl Sync for Later {}

static LATER: Later = Later {
    depth: Cell::new(0),
    things: UnsafeCell::new(Vec::new()),
};

const DEEPEST: usize = 100;

fn free(things: impl Iterator<Item = Value>) {
    let depth = LATER.depth.get();
    if depth >= DEEPEST {
        for thing in things {
            // SAFETY: nothing keeps a reference to the list, and pushing frees nothing.
            unsafe { (*LATER.things.get()).push(thing) };
        }
        return;
    }
    LATER.depth.set(depth + 1);
    things.for_each(drop);
    if depth == 0 {
        // SAFETY: as above. What gets freed here can add more things.
        while let Some(thing) = unsafe { (*LATER.things.get()).pop() } {
            drop(thing);
        }
    }
    LATER.depth.set(depth);
}

/// Whether freeing this can free more things, and so on.
fn can_be_deep(value: &Value) -> bool {
    matches!(
        value,
        Value::List(_) | Value::Tuple(_) | Value::Dict(_) | Value::Instance(_) | Value::Method(_)
    )
}

impl Drop for List {
    fn drop(&mut self) {
        let items = self.0.get_mut();
        if items.iter().any(can_be_deep) {
            free(core::mem::take(items).into_iter());
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // Somebody else can have the fields as well.
        if let Some(fields) = Rc::get_mut(&mut self.fields) {
            let fields = fields.get_mut();
            if fields.iter().any(|(_, value)| can_be_deep(value)) {
                let values: Vec<Value> = fields.iter().map(|(_, value)| value.clone()).collect();
                *fields = Dict::new();
                free(values.into_iter());
            }
        }
    }
}

//! Classes with their fields and methods. They stay until the app ends.

use super::object::{self, Object};
use super::{Image, Native};
use crate::package::dex::Code;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, OnceCell};

/// What the flags of classes, fields and methods mean.
pub mod flags {
    pub const PUBLIC: u32 = 0x1;
    pub const STATIC: u32 = 0x8;
    pub const FINAL: u32 = 0x10;
    pub const SYNCHRONIZED: u32 = 0x20;
    pub const NATIVE: u32 = 0x100;
    pub const INTERFACE: u32 = 0x200;
    pub const ABSTRACT: u32 = 0x400;
}

#[derive(Clone, Copy)]
pub enum Kind {
    Object,
    /// An array of this.
    Array(&'static Class),
    /// A number, with the letter that stands for it.
    Primitive(u8),
}

/// How far the code that prepares a class has come.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    New,
    /// The thread with this number runs it.
    Starting(u32),
    Ready,
    Failed,
}

pub struct Class {
    /// As code names it, such as "Ljava/lang/String;".
    pub name: &'static str,
    pub flags: u32,
    pub kind: Kind,
    pub parent: Option<&'static Class>,
    /// All interfaces, also those of the parent and of other interfaces.
    pub interfaces: Vec<&'static Class>,
    /// Only the ones that the class itself names.
    pub own_interfaces: Vec<&'static Class>,
    /// How large its objects are, in bytes.
    pub size: u32,
    /// Where its objects refer to others.
    pub references: Vec<u32>,
    /// Where they refer to one without keeping it.
    pub weak: Option<u32>,
    /// Those that the class adds.
    pub fields: Vec<&'static Field>,
    pub methods: Vec<&'static Method>,
    /// The methods that a class can replace, each at the same place as in its parent.
    pub table: Vec<&'static Method>,
    pub state: Cell<State>,
    pub image: Option<&'static Image>,
    /// The object that stands for it in the app.
    pub object: Cell<Object>,
    /// The array of this, once someone needs it.
    pub array: Cell<Option<&'static Class>>,
}

pub struct Field {
    /// Its class. Use `class` to get that.
    pub owner: *const Class,
    pub name: &'static str,
    pub kind: &'static str,
    pub flags: u32,
    /// Where it is in an object.
    pub offset: u32,
    /// What it is, if it belongs to the class.
    pub value: Cell<u64>,
}

pub struct Method {
    /// Its class. Use `class` to get that.
    pub owner: *const Class,
    pub name: &'static str,
    /// What it takes and returns, such as "(ILjava/lang/String;)V".
    pub shape: &'static str,
    pub flags: u32,
    /// Its place in the table of the class, if others can replace it.
    pub place: Option<u32>,
    /// How many registers its arguments take, with the object.
    pub inputs: usize,
    pub code: OnceCell<Code>,
    /// Where the code is in the file, or zero.
    pub code_place: usize,
    pub native: Cell<Option<Native>>,
}

// SAFETY: only the thread that has the machine's lock uses any of them.
unsafe impl Sync for Class {}
unsafe impl Sync for Field {}
unsafe impl Sync for Method {}

impl Class {
    pub fn leak(self) -> &'static Self {
        Box::leak(Box::new(self))
    }

    pub fn short(&'static self) -> u32 {
        object::shorten(self as *const Self as usize).expect("classes are near the objects")
    }

    pub fn is_primitive(&self) -> bool {
        matches!(self.kind, Kind::Primitive(_))
    }

    pub fn is_interface(&self) -> bool {
        self.flags & flags::INTERFACE != 0
    }

    pub fn is_same(&self, other: &Self) -> bool {
        core::ptr::eq(self, other)
    }

    /// The size of one item, for an array.
    pub fn item_size(&self) -> usize {
        match self.kind {
            Kind::Array(item) => match item.kind {
                Kind::Primitive(letter) => size_of_kind(letter),
                _ => 4,
            },
            _ => 0,
        }
    }

    /// The class and its parents.
    pub fn line(&'static self) -> impl Iterator<Item = &'static Class> {
        core::iter::successors(Some(self), |class| class.parent)
    }

    /// Can an object of this class be used as one of the other?
    pub fn is_a(&'static self, other: &'static Class) -> bool {
        if self.is_same(other) {
            return true;
        }
        if other.is_interface() {
            return self.interfaces.iter().any(|class| class.is_same(other));
        }
        if let (Kind::Array(own), Kind::Array(wanted)) = (self.kind, other.kind) {
            return !own.is_primitive() && !wanted.is_primitive() && own.is_a(wanted);
        }
        self.line().skip(1).any(|class| class.is_same(other))
    }

    /// The name as people write it, such as "java.lang.String".
    pub fn full_name(&self) -> String {
        match self.kind {
            Kind::Primitive(letter) => primitive_name(letter).into(),
            Kind::Array(_) => self.name.replace('/', "."),
            Kind::Object => self.name[1..self.name.len() - 1].replace('/', "."),
        }
    }

    pub fn own_method(&self, name: &str, shape: &str) -> Option<&'static Method> {
        let mut methods = self.methods.iter();
        let method = methods.find(|method| method.name == name && method.shape == shape);
        method.copied()
    }

    /// Finds a method in the class, its parents, and then its interfaces.
    pub fn find_method(&'static self, name: &str, shape: &str) -> Option<&'static Method> {
        let mut line = self.line();
        let own = line.find_map(|class| class.own_method(name, shape));
        own.or_else(|| self.find_in_interfaces(name, shape))
    }

    /// An interface can have code of its own for a method. The one that is closest to
    /// the class counts.
    fn find_in_interfaces(&self, name: &str, shape: &str) -> Option<&'static Method> {
        let mut best: Option<&'static Method> = None;
        for class in &self.interfaces {
            let Some(method) = class.own_method(name, shape) else {
                continue;
            };
            let is_better = best.is_none_or(|best| {
                let is_closer = method.class().is_a(best.class());
                let has_code = method.flags & flags::ABSTRACT == 0;
                is_closer || (has_code && best.flags & flags::ABSTRACT != 0)
            });
            if is_better {
                best = Some(method);
            }
        }
        best
    }

    /// The code that a method stands for in objects of this class.
    pub fn choose(&'static self, method: &'static Method) -> Option<&'static Method> {
        if let Some(place) = method.place
            && !method.class().is_interface()
        {
            return self.table.get(place as usize).copied();
        }
        let is_it = |other: &&&'static Method| {
            other.name.as_ptr() == method.name.as_ptr() && other.shape == method.shape
        };
        let own = self.table.iter().find(is_it).copied();
        own.filter(|own| own.flags & flags::ABSTRACT == 0)
            .or_else(|| self.find_in_interfaces(method.name, method.shape))
    }

    pub fn find_field(&'static self, name: &str, kind: &str) -> Option<&'static Field> {
        let is_it = |field: &&&'static Field| field.name == name && field.kind == kind;
        self.line().find_map(|class| {
            let own = class.fields.iter().find(is_it);
            let mut others = class.interfaces.iter();
            own.or_else(|| others.find_map(|class| class.fields.iter().find(is_it)))
                .copied()
        })
    }
}

impl Field {
    pub fn class(&self) -> &'static Class {
        // SAFETY: whoever made this has put the class there right after, and it stays.
        unsafe { &*self.owner }
    }

    pub fn is_static(&self) -> bool {
        self.flags & flags::STATIC != 0
    }

    pub fn is_reference(&self) -> bool {
        is_reference(self.kind)
    }
}

impl Method {
    pub fn class(&self) -> &'static Class {
        // SAFETY: whoever made this has put the class there right after, and it stays.
        unsafe { &*self.owner }
    }

    pub fn is(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    /// The code, which gets read when it is needed first.
    pub fn code(&'static self) -> Option<&'static Code> {
        if let Some(code) = self.code.get() {
            return Some(code);
        }
        let image = self.class().image.filter(|_| self.code_place != 0)?;
        let code = image.dex.code(self.code_place).ok()?;
        (code.inputs == self.inputs && code.registers >= code.inputs).then_some(())?;
        Some(self.code.get_or_init(|| code))
    }

    /// The names of the types that it takes, and of the one that it returns.
    pub fn types(&self) -> (Vec<&'static str>, &'static str) {
        types_of(self.shape)
    }
}

pub fn types_of(shape: &'static str) -> (Vec<&'static str>, &'static str) {
    let (mut inputs, output) = shape[1..].split_once(')').unwrap_or(("", "V"));
    let mut types = Vec::new();
    while !inputs.is_empty() {
        let start = inputs.bytes().take_while(|&byte| byte == b'[').count();
        let end = if inputs.as_bytes().get(start) == Some(&b'L') {
            inputs.find(';').map_or(inputs.len(), |end| end + 1)
        } else {
            (start + 1).min(inputs.len())
        };
        let (kind, rest) = inputs.split_at(end);
        types.push(kind);
        inputs = rest;
    }
    (types, output)
}

pub fn is_reference(kind: &str) -> bool {
    matches!(kind.as_bytes()[0], b'L' | b'[')
}

/// How many registers a value takes.
pub fn width_of(letter: u8) -> usize {
    match letter {
        b'V' => 0,
        b'J' | b'D' => 2,
        _ => 1,
    }
}

pub fn size_of_kind(letter: u8) -> usize {
    match letter {
        b'Z' | b'B' => 1,
        b'C' | b'S' => 2,
        b'J' | b'D' => 8,
        _ => 4,
    }
}

pub fn primitive_name(letter: u8) -> &'static str {
    match letter {
        b'Z' => "boolean",
        b'B' => "byte",
        b'C' => "char",
        b'S' => "short",
        b'I' => "int",
        b'J' => "long",
        b'F' => "float",
        b'D' => "double",
        _ => "void",
    }
}

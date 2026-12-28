//! Finds classes, and puts them together from what the files say.

use super::class::{Class, Field, Kind, Method, State, flags, size_of_kind, types_of, width_of};
use super::errors::throw;
use super::object::{FIELDS, NULL, Object};
use super::threads::Thread;
use super::{Image, Known, Machine, Outcome, machine};
use crate::natives;
use crate::package::dex::{ClassEntry, Dex, FieldEntry, MethodEntry, NONE, Start};
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, OnceCell};
use core::mem::MaybeUninit;

/// Parents and interfaces deeper than this only come from broken files.
const DEEPEST: usize = 200;

impl Machine {
    /// Adds a file with code. Classes that are already there win.
    pub fn add_code(&self, dex: Dex) -> crate::package::Result<()> {
        let image = Image::leak(dex);
        let mut index = self.index.borrow_mut();
        for entry in image.dex.classes() {
            let entry = entry?;
            let name = image.dex.type_name(entry.kind)?;
            index.entry(name).or_insert_with(|| (image, Rc::new(entry)));
        }
        self.images.borrow_mut().push(image);
        Ok(())
    }

    /// Loads the classes that everything else needs.
    pub fn start(&self, thread: &Thread) -> Outcome<()> {
        let class = |name: &str| self.class(thread, name);
        let known = Known {
            object: class("Ljava/lang/Object;")?,
            text: class("Ljava/lang/String;")?,
            class: class("Ljava/lang/Class;")?,
            throwable: class("Ljava/lang/Throwable;")?,
            letters: class("[C")?,
        };
        let _ = self.known.set(known);
        super::errors::prepare(thread);
        Ok(())
    }

    pub fn has_class(&self, name: &str) -> bool {
        self.classes.borrow().contains_key(name) || self.index.borrow().contains_key(name)
    }

    /// Finds a class by a name such as "Ljava/lang/String;", "[I" or "I".
    pub fn class(&self, thread: &Thread, name: &str) -> Outcome<&'static Class> {
        self.class_at(thread, name, 0)
    }

    fn class_at(&self, thread: &Thread, name: &str, depth: usize) -> Outcome<&'static Class> {
        if let Some(class) = self.classes.borrow().get(name) {
            return Ok(class);
        }
        let class = match name.as_bytes() {
            [b'[', ..] => self.array_class(thread, name, depth)?,
            [letter] => simple_class(self.name(name), Kind::Primitive(*letter)),
            _ => {
                let found = self.index.borrow().get(name).cloned();
                let Some((image, entry)) = found else {
                    // Without the basic classes, nothing can be thrown.
                    assert!(self.known.get().is_some(), "{name} is missing");
                    let name = name.trim_start_matches('L').trim_end_matches(';');
                    let name = name.replace('/', ".");
                    return throw(thread, "java/lang/NoClassDefFoundError", &name);
                };
                if depth > DEEPEST {
                    return throw(thread, "java/lang/ClassCircularityError", name);
                }
                let built = self.build(thread, image, &entry, depth)?;
                match built {
                    Ok(class) => class,
                    Err(problem) => {
                        let message = format!("{name}: {problem}");
                        return throw(thread, "java/lang/ClassFormatError", &message);
                    }
                }
            }
        };
        self.classes.borrow_mut().insert(class.name, class);
        Ok(class)
    }

    fn array_class(&self, thread: &Thread, name: &str, depth: usize) -> Outcome<&'static Class> {
        let item = self.class_at(thread, &name[1..], depth + 1)?;
        let object = self.class_at(thread, "Ljava/lang/Object;", depth + 1)?;
        let mut interfaces = Vec::new();
        for name in ["Ljava/lang/Cloneable;", "Ljava/io/Serializable;"] {
            interfaces.push(self.class_at(thread, name, depth + 1)?);
        }
        let mut class = plain_class(self.name(name), Kind::Array(item));
        class.parent = Some(object);
        class.own_interfaces = interfaces.clone();
        class.interfaces = interfaces;
        class.table = object.table.clone();
        let class = class.leak();
        item.array.set(Some(class));
        Ok(class)
    }

    fn build(
        &self,
        thread: &Thread,
        image: &'static Image,
        entry: &ClassEntry,
        depth: usize,
    ) -> Outcome<Result<&'static Class, &'static str>> {
        let dex = &image.dex;
        let find = |kind: u32| match dex.type_name(kind) {
            Ok(name) => self.class_at(thread, &name, depth + 1).map(Ok),
            Err(problem) => Ok(Err(problem)),
        };
        let mut parent = None;
        if entry.parent != NONE {
            match find(entry.parent)? {
                Ok(class) => parent = Some(class),
                Err(problem) => return Ok(Err(problem)),
            }
        }
        let mut own_interfaces = Vec::new();
        for &kind in &entry.interfaces {
            match find(kind)? {
                Ok(class) => own_interfaces.push(class),
                Err(problem) => return Ok(Err(problem)),
            }
        }
        Ok(self.put_together(image, entry, parent, own_interfaces))
    }

    fn put_together(
        &self,
        image: &'static Image,
        entry: &ClassEntry,
        parent: Option<&'static Class>,
        own_interfaces: Vec<&'static Class>,
    ) -> Result<&'static Class, &'static str> {
        let dex = &image.dex;
        let data = dex.class_data(entry)?;
        let mut class = plain_class(self.name(&dex.type_name(entry.kind)?), Kind::Object);
        class.flags = entry.flags;
        class.image = Some(image);
        class.size = FIELDS;
        if let Some(parent) = parent {
            if parent.is_interface() || !matches!(parent.kind, Kind::Object) {
                return Err("its parent is no class");
            }
            class.size = parent.size;
            class.references.clone_from(&parent.references);
            class.weak = parent.weak;
            class.interfaces.clone_from(&parent.interfaces);
            class.table.clone_from(&parent.table);
        }
        for &own in &own_interfaces {
            for &each in own.interfaces.iter().chain([&own]) {
                if !class.interfaces.iter().any(|other| other.is_same(each)) {
                    class.interfaces.push(each);
                }
            }
        }
        class.own_interfaces = own_interfaces;
        class.parent = parent;

        // Fields and methods have the address of their class, which is not there yet.
        let place: &'static mut MaybeUninit<Class> = Box::leak(Box::new(MaybeUninit::uninit()));
        let owner = place.as_ptr();
        let starts = dex.starts(entry)?;
        for (number, field) in data.static_fields.iter().enumerate() {
            let start = starts.get(number);
            let field = self.static_field(owner, image, field, start)?;
            class.fields.push(field);
        }
        self.place_fields(&mut class, owner, image, &data.fields)?;
        for (entries, can_replace) in [(&data.direct, false), (&data.replaceable, true)] {
            for entry in entries {
                self.add_method(&mut class, owner, image, entry, can_replace)?;
            }
        }
        class.size = class.size.next_multiple_of(8);
        Ok(place.write(class))
    }

    fn static_field(
        &self,
        owner: *const Class,
        image: &'static Image,
        entry: &FieldEntry,
        start: Option<&Start>,
    ) -> Result<&'static Field, &'static str> {
        let member = image.dex.field(entry.field)?;
        let field = Field {
            owner,
            name: self.name(&image.dex.text(member.name)?),
            kind: self.name(&image.dex.type_name(member.kind)?),
            flags: entry.flags | flags::STATIC,
            offset: 0,
            value: Cell::new(match start {
                Some(&Start::Number(number)) => number as u64,
                Some(&Start::Float(number)) => number.to_bits().into(),
                Some(&Start::Double(number)) => number.to_bits(),
                // The object for it gets made when the class starts.
                Some(&Start::Text(text)) => text.into(),
                Some(&Start::Type(kind)) => kind.into(),
                _ => 0,
            }),
        };
        Ok(Box::leak(Box::new(field)))
    }

    /// Gives every field of the objects a place. Large ones come first, so that nothing
    /// is between them.
    fn place_fields(
        &self,
        class: &mut Class,
        owner: *const Class,
        image: &'static Image,
        entries: &[FieldEntry],
    ) -> Result<(), &'static str> {
        let mut found = Vec::new();
        for entry in entries {
            let member = image.dex.field(entry.field)?;
            let kind = self.name(&image.dex.type_name(member.kind)?);
            let size = size_of_kind(kind.as_bytes()[0]) as u32;
            found.push((
                size,
                kind,
                self.name(&image.dex.text(member.name)?),
                entry.flags,
            ));
        }
        let mut order: Vec<usize> = (0..found.len()).collect();
        order.sort_by_key(|&place| core::cmp::Reverse(found[place].0));
        let mut offsets = alloc::vec![0; found.len()];
        for place in order {
            let size = found[place].0;
            class.size = class.size.next_multiple_of(size);
            offsets[place] = class.size;
            class.size += size;
        }
        for ((_, kind, name, own_flags), offset) in found.into_iter().zip(offsets) {
            if class.name == "Ljava/lang/ref/WeakReference;" && name == "object" {
                class.weak = Some(offset);
            } else if super::class::is_reference(kind) {
                class.references.push(offset);
            }
            class.fields.push(Box::leak(Box::new(Field {
                owner,
                name,
                kind,
                flags: own_flags & !flags::STATIC,
                offset,
                value: Cell::new(0),
            })));
        }
        Ok(())
    }

    fn add_method(
        &self,
        class: &mut Class,
        owner: *const Class,
        image: &'static Image,
        entry: &MethodEntry,
        can_replace: bool,
    ) -> Result<(), &'static str> {
        let member = image.dex.method(entry.method)?;
        let name = self.name(&image.dex.text(member.name)?);
        let shape = self.name(&image.dex.shape_name(member.kind)?);
        let is_static = entry.flags & flags::STATIC != 0;
        let same = |other: &&'static Method| {
            other.name.as_ptr() == name.as_ptr() && other.shape.as_ptr() == shape.as_ptr()
        };
        // It takes the place of the same one in the parent.
        let old = class.table.iter().position(same);
        let place = can_replace.then(|| old.unwrap_or(class.table.len()) as u32);
        let kinds = types_of(shape).0.into_iter();
        let widths = kinds.map(|kind| width_of(kind.as_bytes()[0]));
        let method: &'static Method = Box::leak(Box::new(Method {
            owner,
            name,
            shape,
            flags: entry.flags,
            place,
            inputs: widths.sum::<usize>() + usize::from(!is_static),
            code: OnceCell::new(),
            code_place: entry.code,
            native: Cell::new(None),
        }));
        match (place, old) {
            (None, _) => {}
            (Some(_), Some(old)) => class.table[old] = method,
            (Some(_), None) => class.table.push(method),
        }
        class.methods.push(method);
        Ok(())
    }
}

fn plain_class(name: &'static str, kind: Kind) -> Class {
    Class {
        name,
        flags: flags::PUBLIC | flags::FINAL | flags::ABSTRACT,
        kind,
        parent: None,
        interfaces: Vec::new(),
        own_interfaces: Vec::new(),
        size: 0,
        references: Vec::new(),
        weak: None,
        fields: Vec::new(),
        methods: Vec::new(),
        table: Vec::new(),
        state: Cell::new(match kind {
            Kind::Object => State::New,
            _ => State::Ready,
        }),
        image: None,
        object: Cell::new(NULL),
        array: Cell::new(None),
    }
}

fn simple_class(name: &'static str, kind: Kind) -> &'static Class {
    plain_class(name, kind).leak()
}

/// What the numbers in code stand for. Each gets looked up once.
impl Image {
    fn damaged<T>(&self, thread: &Thread, problem: &str) -> Outcome<T> {
        throw(thread, "java/lang/VerifyError", problem)
    }

    pub fn class(&'static self, thread: &Thread, number: u32) -> Outcome<&'static Class> {
        match self.types.get(number as usize) {
            Some(place) => match place.get() {
                Some(class) => Ok(class),
                None => {
                    let name = match self.dex.type_name(number) {
                        Ok(name) => name,
                        Err(problem) => return self.damaged(thread, problem),
                    };
                    let class = machine().class(thread, &name)?;
                    place.set(Some(class));
                    Ok(class)
                }
            },
            None => self.damaged(thread, "there is no such type"),
        }
    }

    fn names(
        &self,
        member: crate::package::dex::Member,
        is_field: bool,
    ) -> Option<(String, String)> {
        let kind = if is_field {
            self.dex.type_name(member.kind).ok()?
        } else {
            self.dex.shape_name(member.kind).ok()?
        };
        Some((self.dex.text(member.name).ok()?, kind))
    }

    pub fn field(&'static self, thread: &Thread, number: u32) -> Outcome<&'static Field> {
        let Some(place) = self.fields.get(number as usize) else {
            return self.damaged(thread, "there is no such field");
        };
        if let Some(field) = place.get() {
            return Ok(field);
        }
        let member = self.dex.field(number);
        let class = member.as_ref().map_or(NONE, |member| member.class);
        let class = self.class(thread, class)?;
        let names = member.ok().and_then(|member| self.names(member, true));
        let (name, kind) = names.unwrap_or_default();
        match class.find_field(&name, &kind) {
            Some(field) => {
                place.set(Some(field));
                Ok(field)
            }
            None => {
                let message = format!("{}.{name}", class.full_name());
                throw(thread, "java/lang/NoSuchFieldError", &message)
            }
        }
    }

    pub fn method(&'static self, thread: &Thread, number: u32) -> Outcome<&'static Method> {
        let Some(place) = self.methods.get(number as usize) else {
            return self.damaged(thread, "there is no such method");
        };
        if let Some(method) = place.get() {
            return Ok(method);
        }
        let member = self.dex.method(number);
        let class = member.as_ref().map_or(NONE, |member| member.class);
        let class = self.class(thread, class)?;
        let names = member.ok().and_then(|member| self.names(member, false));
        let (name, shape) = names.unwrap_or_default();
        let mut found = class.find_method(&name, &shape);
        if found.is_none() && class.is_interface() {
            found = machine().known().object.find_method(&name, &shape);
        }
        match found {
            Some(method) => {
                place.set(Some(method));
                Ok(method)
            }
            None => {
                let message = format!("{}.{name}{shape}", class.full_name());
                throw(thread, "java/lang/NoSuchMethodError", &message)
            }
        }
    }

    pub fn text(&'static self, thread: &Thread, number: u32) -> Outcome<Object> {
        let Some(place) = self.texts.get(number as usize) else {
            return self.damaged(thread, "there is no such text");
        };
        if place.get().is_null() {
            match self.dex.units(number) {
                Ok(units) => place.set(thread.shared_text(units)?),
                Err(problem) => return self.damaged(thread, problem),
            }
        }
        Ok(place.get())
    }
}

impl Thread {
    /// Makes sure that a class is ready for use. Its own code for that runs the first
    /// time.
    pub fn prepare(&self, class: &'static Class) -> Outcome<()> {
        loop {
            match class.state.get() {
                State::Ready => return Ok(()),
                State::Starting(thread) if thread == self.number => return Ok(()),
                State::Starting(_) => self.waiting(|| uno::sleep(1)),
                State::Failed => {
                    let name = class.full_name();
                    return throw(self, "java/lang/NoClassDefFoundError", &name);
                }
                State::New => break,
            }
        }
        class.state.set(State::Starting(self.number));
        let result = self.start_class(class);
        class.state.set(if result.is_ok() {
            State::Ready
        } else {
            State::Failed
        });
        result
    }

    fn start_class(&self, class: &'static Class) -> Outcome<()> {
        if let Some(parent) = class.parent
            && !class.is_interface()
        {
            self.prepare(parent)?;
        }
        if let Some(image) = class.image {
            // Until now, these are only the numbers of what they start with.
            for field in class.fields.iter().filter(|field| field.is_static()) {
                let number = field.value.get() as u32;
                let has_start = field.is_reference() && self.has_start(class, field);
                if has_start {
                    let object = if field.kind == "Ljava/lang/Class;" {
                        self.class_object(image.class(self, number)?)?
                    } else {
                        image.text(self, number)?
                    };
                    field.value.set(object.0.into());
                }
            }
        }
        if let Some(method) = class.own_method("<clinit>", "()V") {
            self.call(method, &[])?;
        }
        Ok(())
    }

    /// Does the file say what a field with an object starts with?
    fn has_start(&self, class: &'static Class, field: &Field) -> bool {
        let find = || {
            let index = machine().index.borrow();
            let (image, entry) = index.get(class.name)?;
            let starts = image.dex.starts(entry).ok()?;
            let mut statics = class.fields.iter().filter(|field| field.is_static());
            let place = statics.position(|other| core::ptr::eq(*other, field))?;
            Some(matches!(
                starts.get(place)?,
                Start::Text(_) | Start::Type(_)
            ))
        };
        find().unwrap_or(false)
    }

    /// The object that stands for a class.
    pub fn class_object(&self, class: &'static Class) -> Outcome<Object> {
        if class.object.get().is_null() {
            let known = machine().known().class;
            let object = self.new_object(known)?;
            let field = known
                .find_field("number", "I")
                .expect("this is our own class");
            object.set(field.offset, class.short());
            class.object.set(object);
        }
        Ok(class.object.get())
    }

    /// The code for a method that is written in here.
    pub fn native(&self, method: &'static Method) -> Outcome<super::Native> {
        if let Some(native) = method.native.get() {
            return Ok(native);
        }
        let class = &method.class().name[1..method.class().name.len() - 1];
        match natives::find(class, method.name) {
            Some(native) => {
                method.native.set(Some(native));
                Ok(native)
            }
            None => {
                let message = format!("{class}.{}{}", method.name, method.shape);
                throw(self, "java/lang/UnsatisfiedLinkError", &message)
            }
        }
    }
}

/// The class that an object of `java.lang.Class` stands for.
pub fn class_of(object: Object) -> &'static Class {
    let known = machine().known().class;
    let field = known
        .find_field("number", "I")
        .expect("this is our own class");
    // SAFETY: only `class_object` writes there, and classes stay.
    unsafe { &*(super::object::lengthen(object.get(field.offset)) as *const Class) }
}

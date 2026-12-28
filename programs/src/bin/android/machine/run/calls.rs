//! Calls, returning from them, and errors.

use super::Run;
use crate::machine::class::{Method, flags};
use crate::machine::errors::throw;
use crate::machine::object::{NULL, Object};
use crate::machine::threads::{Args, Frame, Thread};
use crate::machine::{Outcome, Thrown, machine};
use crate::package::dex::NONE;
use alloc::format;
use alloc::vec::Vec;
use core::cell::Cell;

impl Thread {
    /// Calls a method from in here. The arguments are as in registers, so numbers of 64
    /// bits take two. This does not look for a replacement in the class of the object.
    pub fn call(&self, method: &'static Method, arguments: &[u32]) -> Outcome {
        if !self.can_nest() {
            return throw(self, "java/lang/StackOverflowError", "");
        }
        self.nesting.set(self.nesting.get() + 1);
        let top = self.top.get();
        let result = self.call_inner(method, arguments);
        self.top.set(top);
        self.nesting.set(self.nesting.get() - 1);
        result
    }

    /// Calls the method that an object has for this one.
    pub fn call_on(&self, object: Object, method: &'static Method, rest: &[u32]) -> Outcome {
        let method = object.class().choose(method).unwrap_or(method);
        let mut arguments = Vec::with_capacity(rest.len() + 1);
        arguments.push(object.0);
        arguments.extend_from_slice(rest);
        self.call(method, &arguments)
    }

    fn call_inner(&self, method: &'static Method, arguments: &[u32]) -> Outcome {
        let top = self.top.get();
        if arguments.len() != method.inputs {
            return throw(
                self,
                "java/lang/IllegalArgumentException",
                "wrong number of arguments",
            );
        }
        if top + arguments.len() > self.stack.len() {
            return throw(self, "java/lang/StackOverflowError", "");
        }
        for (register, &argument) in self.stack[top..].iter().zip(arguments) {
            register.set(argument);
        }
        if method.is(flags::NATIVE) {
            return self.call_native(method);
        }
        let first = self.frames.borrow().len();
        let mut run = self.enter_method(method, first, None)?;
        loop {
            match run.steps() {
                Ok(value) => return Ok(value),
                Err(thrown) => run.catch(thrown)?,
            }
        }
    }

    /// Runs code in here for a method. The arguments are already behind the registers
    /// that are in use.
    fn call_native(&self, method: &'static Method) -> Outcome {
        let native = self.native(method)?;
        let top = self.top.get();
        let end = top + method.inputs;
        self.top.set(end);
        let locked = self.lock_for(method, top)?;
        let result = native(self, Args(&self.stack[top..end]));
        if !locked.is_null() {
            self.exit(locked)?;
        }
        self.top.set(top);
        result
    }

    /// Locks the object that the whole method needs, if there is one.
    fn lock_for(&self, method: &'static Method, arguments: usize) -> Outcome<Object> {
        if !method.is(flags::SYNCHRONIZED) {
            return Ok(NULL);
        }
        let object = if method.is(flags::STATIC) {
            self.class_object(method.class())?
        } else {
            Object(self.stack[arguments].get())
        };
        self.enter(object);
        Ok(object)
    }

    /// Makes room for the registers of a method. Its arguments are already behind the
    /// ones that are in use, and have to be the last registers in there.
    fn enter_method<'a>(
        &'a self,
        method: &'static Method,
        first: usize,
        before: Option<&Run>,
    ) -> Outcome<Run<'a>> {
        let (Some(code), Some(image)) = (method.code(), method.class().image) else {
            let message = format!("{}.{}", method.class().full_name(), method.name);
            return throw(self, "java/lang/AbstractMethodError", &message);
        };
        let base = self.top.get();
        let end = base + code.registers;
        if end + 16 > self.stack.len() {
            return throw(self, "java/lang/StackOverflowError", "");
        }
        let registers = &self.stack[base..end];
        let others = code.registers - code.inputs;
        for place in (0..code.inputs).rev() {
            registers[others + place].set(registers[place].get());
        }
        registers[..others]
            .iter()
            .for_each(|register| register.set(0));
        self.top.set(end);
        let locked = self.lock_for(method, base + others)?;
        self.frames.borrow_mut().push(Frame {
            method,
            pc: Cell::new(0),
            base,
            locked,
        });
        Ok(Run {
            thread: self,
            image,
            code,
            registers,
            pc: 0,
            first,
            result: 0,
            error: NULL,
            turns: before.map_or(0, |run| run.turns),
        })
    }
}

impl Run<'_> {
    /// Calls the method that an instruction names. Returns where to go on, if that is in
    /// another method now.
    pub(super) fn call_method(&mut self, unit: u32, pc: usize) -> Outcome<Option<usize>> {
        const VIRTUAL: u32 = 0;
        const PARENT: u32 = 1;
        const STATIC: u32 = 3;
        const INTERFACE: u32 = 4;
        const FIRST: u32 = 0x6E;
        const FIRST_RANGE: u32 = 0x74;

        let (number, list) = (self.unit(pc + 1), self.unit(pc + 2));
        let is_range = unit & 0xFF >= FIRST_RANGE;
        let kind = (unit & 0xFF) - if is_range { FIRST_RANGE } else { FIRST };
        self.frame_pc(pc);
        let thread = self.thread;
        let mut method = self.image.method(thread, number)?;
        let top = thread.top.get();
        let count = if is_range { unit >> 8 } else { unit >> 12 } as usize;
        if count != method.inputs || method.is(flags::STATIC) != (kind == STATIC) {
            return throw(
                thread,
                "java/lang/IncompatibleClassChangeError",
                method.name,
            );
        }
        if kind == STATIC {
            self.ready(method.class())?;
        }
        let Some(places) = thread.stack.get(top..top + count) else {
            return throw(thread, "java/lang/StackOverflowError", "");
        };
        if is_range {
            let first = list as usize;
            for (to, from) in places.iter().zip(&self.registers[first..first + count]) {
                to.set(from.get());
            }
        } else {
            let numbers = [
                list & 15,
                list >> 4 & 15,
                list >> 8 & 15,
                list >> 12,
                unit >> 8 & 15,
            ];
            for (to, from) in places.iter().zip(numbers) {
                to.set(self.get(from));
            }
        }
        if kind != STATIC {
            let object = Object(places[0].get());
            if object.is_null() {
                let message = format!("{}.{} of nothing", method.class().full_name(), method.name);
                return throw(thread, "java/lang/NullPointerException", &message);
            }
            let found = match kind {
                VIRTUAL if method.place.is_none() => Some(method),
                VIRTUAL | INTERFACE => object.class().choose(method),
                PARENT if !method.class().is_interface() => {
                    let class = self.method().class();
                    class.parent.and_then(|parent| parent.choose(method))
                }
                _ => Some(method),
            };
            let Some(found) = found else {
                return throw(thread, "java/lang/AbstractMethodError", method.name);
            };
            method = found;
        }
        if method.is(flags::NATIVE) {
            self.result = thread.call_native(method)?;
            return Ok(None);
        }
        let called = thread.enter_method(method, self.first, Some(self))?;
        *self = called;
        Ok(Some(0))
    }

    /// Notes where this method is, before something else runs.
    fn frame_pc(&self, pc: usize) {
        if let Some(frame) = self.thread.frames.borrow().last() {
            frame.pc.set(pc);
        }
    }

    fn method(&self) -> &'static Method {
        let frames = self.thread.frames.borrow();
        frames.last().expect("this method runs").method
    }

    /// Returns from the method. Gives the place to go on at in the one before, unless
    /// that is not in this loop.
    pub(super) fn leave(&mut self, value: u64) -> Outcome<Option<usize>> {
        self.drop_frame()?;
        if self.thread.frames.borrow().len() == self.first {
            return Ok(None);
        }
        self.go_back();
        self.result = value;
        // Calls have three units.
        Ok(Some(self.pc + 3))
    }

    fn drop_frame(&mut self) -> Outcome<()> {
        let frame = self.thread.frames.borrow_mut().pop();
        let frame = frame.expect("this method runs");
        self.thread.top.set(frame.base);
        if frame.locked.is_null() {
            return Ok(());
        }
        self.thread.exit(frame.locked)
    }

    /// Goes on with the last method that is still there.
    fn go_back(&mut self) {
        let frames = self.thread.frames.borrow();
        let frame = frames.last().expect("there is one more");
        self.code = frame.method.code().expect("it has run before");
        self.image = frame.method.class().image.expect("it has run before");
        self.registers = &self.thread.stack[frame.base..frame.base + self.code.registers];
        self.pc = frame.pc.get();
    }

    /// Finds the part of a method that handles an error. Fails with the same one if none
    /// of the methods in this loop does.
    pub(super) fn catch(&mut self, thrown: Thrown) -> Outcome<()> {
        let mut pc = self.pc as u32;
        // The error can come from entering a method, which has no part in this yet.
        loop {
            let watches = self.code.watches.iter();
            for watch in watches.filter(|watch| (watch.start..watch.end).contains(&pc)) {
                for &(kind, handler) in &watch.handlers {
                    if kind == NONE || self.handles(kind, thrown.0) {
                        let frames = self.thread.frames.borrow();
                        let base = frames.last().expect("this method runs").base;
                        self.thread.top.set(base + self.registers.len());
                        self.pc = handler as usize;
                        self.error = thrown.0;
                        return Ok(());
                    }
                }
            }
            let _ = self.drop_frame();
            if self.thread.frames.borrow().len() == self.first {
                return Err(thrown);
            }
            self.go_back();
            pc = self.pc as u32;
        }
    }

    fn handles(&self, kind: u32, error: Object) -> bool {
        // An app can name errors that this has no class for. Those never happen.
        let name = self.image.dex.type_name(kind).unwrap_or_default();
        machine().has_class(&name)
            && self
                .image
                .class(self.thread, kind)
                .is_ok_and(|class| error.class().is_a(class))
    }
}

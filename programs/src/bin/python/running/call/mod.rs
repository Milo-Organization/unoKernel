//! Calls functions, and makes instances of classes.

mod class;
mod given;
use given::listed;

use super::machine::Machine;
use super::run::{Exit, Frame};
use crate::values::dict::Dict;
use crate::values::text::Text;
use crate::values::value::{
    Class, Function, Generator, Given, Instance, Native, Outcome, Run, Takes, Value, Wrapper,
};
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

impl Machine {
    pub fn call_with(&self, function: &Value, arguments: Vec<Value>) -> Outcome {
        self.call(function, arguments.into())
    }

    pub fn call(&self, function: &Value, mut given: Given) -> Outcome {
        match function {
            Value::Function(function) => self.call_function(function, given),
            Value::Native(native) => self.call_native(native, given),
            Value::Method(method) => {
                given.list.insert(0, method.object.clone());
                self.call(&method.function, given)
            }
            Value::Class(class) => self.construct(class, given),
            Value::Wrapper(wrapper) if matches!(**wrapper, Wrapper::Static(_)) => {
                let Wrapper::Static(function) = &**wrapper else {
                    return Ok(Value::None);
                };
                self.call(function, given)
            }
            Value::Instance(instance) => {
                let found = instance.class.borrow().find_own(&self.names.call);
                let Some(found) = found else {
                    return Err(self.not_callable(function));
                };
                let found = self.bind(&found, function)?;
                self.deeper(|| self.call(&found, given))
            }
            _ => Err(self.not_callable(function)),
        }
    }

    fn not_callable(&self, value: &Value) -> Value {
        let name = self.type_name(value);
        self.type_error(format!("'{name}' object is not callable"))
    }

    pub fn is_callable(&self, value: &Value) -> bool {
        match value {
            Value::Function(_) | Value::Native(_) | Value::Method(_) | Value::Class(_) => true,
            Value::Instance(instance) => {
                instance.class.borrow().find_own(&self.names.call).is_some()
            }
            _ => false,
        }
    }

    pub fn call_native(&self, native: &Native, mut given: Given) -> Outcome {
        if native.takes == Takes::Inner
            && let Some(first) = given.list.first_mut()
            && let Some(inner) = first.inner()
        {
            *first = inner;
        }
        match &native.run {
            Run::Plain(run) => run(self, given),
            Run::Closure(run) => run(self, given),
        }
    }

    pub fn call_function(&self, function: &Rc<Function>, given: Given) -> Outcome {
        let frame = self.fill(function, given)?;
        self.start(function, frame)
    }

    /// Runs a frame whose arguments are in place, or makes a generator of it.
    pub fn start(&self, function: &Function, mut frame: Frame) -> Outcome {
        if function.code.is_generator {
            return Ok(Value::Generator(Rc::new(Generator {
                name: function.code.full_name.clone(),
                frame: RefCell::new(Some(Box::new(frame))),
                is_running: Cell::new(false),
                has_started: Cell::new(false),
            })));
        }
        self.deeper(|| match self.run(&mut frame, None)? {
            Exit::Return(value) | Exit::Yield(value) => Ok(value),
        })
    }

    /// Puts arguments into the slots of a new frame.
    pub fn fill(&self, function: &Function, given: Given) -> Outcome<Frame> {
        let code = &function.code;
        let mut given_named = given.named;
        let mut slots = given.list;
        let count = slots.len();
        let mut rest = Vec::new();
        if count > code.positional {
            rest = slots.split_off(code.positional);
            if !code.has_star {
                return Err(self.too_many(function, count));
            }
        }
        slots.reserve_exact(code.slots() + 8);
        slots.resize_with(code.slots(), || Value::Missing);
        let mut others = Dict::new();
        let named = code.positional + code.named_only;
        for (name, value) in given_named.drain(..) {
            let known = &code.locals[code.positional_only..named];
            if let Some(place) = known
                .iter()
                .position(|one| Rc::ptr_eq(one, &name) || **one == *name)
            {
                let slot = &mut slots[code.positional_only + place];
                if !slot.is_missing() {
                    return Err(self.argument_error(
                        function,
                        format!("got multiple values for argument '{}'", name.as_str()),
                    ));
                }
                *slot = value;
            } else if code.has_double_star {
                if others.find_text(&name).is_some() {
                    return Err(self.argument_error(
                        function,
                        format!(
                            "got multiple values for keyword argument '{}'",
                            name.as_str()
                        ),
                    ));
                }
                others.set_text(&name, value);
            } else if code.locals[..code.positional_only].contains(&name) {
                return Err(self.argument_error(
                    function,
                    format!(
                        "got some positional-only arguments passed as keyword arguments: '{}'",
                        name.as_str()
                    ),
                ));
            } else {
                return Err(self.argument_error(
                    function,
                    format!("got an unexpected keyword argument '{}'", name.as_str()),
                ));
            }
        }
        if count < code.positional {
            let defaults = function.defaults.borrow();
            let first = code.positional - defaults.len().min(code.positional);
            for (place, value) in defaults.iter().enumerate() {
                let slot = &mut slots[first + place];
                if slot.is_missing() {
                    *slot = value.clone();
                }
            }
            let is_missing = |place: &usize| slots[*place].is_missing();
            let missing: Vec<usize> = (0..code.positional).filter(is_missing).collect();
            self.check_missing(function, &missing, "positional")?;
        }
        if code.named_only > 0 {
            let mut missing = Vec::new();
            for place in code.positional..named {
                if slots[place].is_missing() {
                    match function.named_defaults.borrow().text(&code.locals[place]) {
                        Some(value) => slots[place] = value.clone(),
                        None => missing.push(place),
                    }
                }
            }
            self.check_missing(function, &missing, "keyword-only")?;
        }
        let mut place = named;
        if code.has_star {
            slots[place] = Value::tuple(rest);
            place += 1;
        }
        if code.has_double_star {
            slots[place] = Value::dict(others);
        }
        Ok(self.frame(function, slots, None))
    }

    /// `slots` has the arguments, and room for everything else.
    pub fn frame(
        &self,
        function: &Function,
        mut slots: Vec<Value>,
        names: Option<crate::values::dict::SharedDict>,
    ) -> Frame {
        let code = &function.code;
        let mut cells = Vec::with_capacity(code.cells.len() + function.cells.len());
        for _ in &code.cells {
            cells.push(Rc::new(RefCell::new(Value::Missing)));
        }
        for &(slot, cell) in &code.cell_parameters {
            let value = core::mem::replace(&mut slots[slot as usize], Value::Missing);
            *cells[cell as usize].borrow_mut() = value;
        }
        cells.extend(function.cells.iter().cloned());
        Frame {
            code: code.clone(),
            globals: function.globals.clone(),
            names,
            space: None,
            stack: slots,
            cells,
            handlers: Vec::new(),
            at: 0,
            handled: Vec::new(),
        }
    }

    fn argument_error(&self, function: &Function, message: String) -> Value {
        let own = function
            .fields
            .borrow()
            .text(&self.names.full_name)
            .and_then(Value::as_text);
        let name = own.unwrap_or_else(|| function.code.full_name.clone());
        self.type_error(format!("{}() {message}", name.as_str()))
    }

    fn too_many(&self, function: &Function, count: usize) -> Value {
        let code = &function.code;
        let defaults = function.defaults.borrow().len();
        let takes = if defaults > 0 {
            format!("from {} to {}", code.positional - defaults, code.positional)
        } else {
            format!("{}", code.positional)
        };
        let plural = if code.positional == 1 && defaults == 0 {
            ""
        } else {
            "s"
        };
        let was = if count == 1 { "was" } else { "were" };
        self.argument_error(
            function,
            format!("takes {takes} positional argument{plural} but {count} {was} given"),
        )
    }

    fn check_missing(&self, function: &Function, places: &[usize], kind: &str) -> Outcome<()> {
        if places.is_empty() {
            return Ok(());
        }
        let names: Vec<_> = places
            .iter()
            .map(|&place| &function.code.locals[place])
            .collect();
        let plural = if names.len() == 1 { "" } else { "s" };
        let count = names.len();
        let names = listed(&names);
        let message = format!("missing {count} required {kind} argument{plural}: {names}");
        Err(self.argument_error(function, message))
    }

    /// Makes a value of a built-in class, or what a class adds to one.
    pub fn make(&self, class: &Rc<Class>, given: Given) -> Outcome {
        match class.built_in().make {
            Some(make) => make(self, class, given),
            None => {
                let name = class.name.as_str();
                Err(self.type_error(format!("cannot create '{name}' instances")))
            }
        }
    }

    /// If `class` is not the built-in one itself, puts an instance around the value.
    pub fn wrap(&self, class: &Rc<Class>, value: Value) -> Value {
        if class.is_built_in {
            return value;
        }
        let instance = Instance::new(class.clone());
        *instance.inner.borrow_mut() = value;
        Value::Instance(Rc::new(instance))
    }

    /// Calls a method that a class has written itself, if there is one.
    pub fn call_own(
        &self,
        value: &Value,
        name: &Rc<Text>,
        arguments: Vec<Value>,
    ) -> Outcome<Option<Value>> {
        let Some(method) = self.own_method(value, name) else {
            return Ok(None);
        };
        let method = self.bind(&method, value)?;
        self.deeper(|| self.call_with(&method, arguments)).map(Some)
    }

    /// Finds a method that is written in Python.
    pub fn own_method(&self, value: &Value, name: &Rc<Text>) -> Option<Value> {
        match value {
            Value::Instance(instance) => instance.class.borrow().find_own(name),
            Value::Class(class) => class.meta.as_ref()?.find_own(name),
            _ => None,
        }
    }

    pub fn call_method(&self, value: &Value, name: &str, arguments: Vec<Value>) -> Outcome {
        let method = self.attribute(value, &self.text(name))?;
        self.call_with(&method, arguments)
    }
}

impl Value {
    /// The built-in value that an instance extends.
    pub fn inner(&self) -> Option<Self> {
        let Self::Instance(instance) = self else {
            return None;
        };
        let inner = instance.inner.borrow();
        (!inner.is_missing()).then(|| inner.clone())
    }

    /// This value, or the built-in one in it.
    pub fn plain(&self) -> Self {
        self.inner().unwrap_or_else(|| self.clone())
    }
}

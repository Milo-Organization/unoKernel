//! Calls functions, and makes instances of classes.

use super::dict::Dict;
use super::machine::Machine;
use super::run::{Exit, Frame};
use super::text::Text;
use super::value::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

impl From<Vec<Value>> for Given {
    fn from(list: Vec<Value>) -> Self {
        Self {
            list,
            named: Vec::new(),
        }
    }
}

impl Given {
    /// Takes the first argument, which is the object of a method.
    pub fn this(&mut self) -> Value {
        if self.list.is_empty() {
            return Value::Missing;
        }
        self.list.remove(0)
    }

    /// Puts arguments in the order of their names. The ones after `needed` can be
    /// missing.
    pub fn fixed<const N: usize>(
        self,
        machine: &Machine,
        function: &str,
        names: [&str; N],
        needed: usize,
    ) -> Outcome<[Value; N]> {
        let mut values = [const { Value::Missing }; N];
        let count = self.list.len();
        if count > N {
            let message = match N {
                0 => format!("{function}() takes no arguments ({count} given)"),
                1 if needed == 1 => {
                    format!("{function}() takes exactly one argument ({count} given)")
                }
                1 => format!("{function} expected at most 1 argument, got {count}"),
                _ => format!("{function} expected at most {N} arguments, got {count}"),
            };
            return Err(machine.type_error(message));
        }
        for (place, value) in self.list.into_iter().enumerate() {
            values[place] = value;
        }
        for (name, value) in self.named {
            let Some(place) = names.iter().position(|one| *one == name.as_str()) else {
                let name = name.as_str();
                let message = format!("{function}() got an unexpected keyword argument '{name}'");
                return Err(machine.type_error(message));
            };
            if !values[place].is_missing() {
                let name = name.as_str();
                let message = format!("{function}() got multiple values for argument '{name}'");
                return Err(machine.type_error(message));
            }
            values[place] = value;
        }
        if let Some(place) = values[..needed].iter().position(Value::is_missing) {
            let message = if N == 1 {
                format!("{function}() takes exactly one argument (0 given)")
            } else if count == 0 {
                let plural = if needed == 1 { "" } else { "s" };
                format!("{function} expected at least {needed} argument{plural}, got 0")
            } else {
                let name = names[place];
                format!(
                    "{function}() missing required argument '{name}' (pos {})",
                    place + 1
                )
            };
            return Err(machine.type_error(message));
        }
        Ok(values)
    }

    /// Takes one argument out that has a name.
    pub fn named(&mut self, name: &str) -> Option<Value> {
        let place = self
            .named
            .iter()
            .position(|(one, _)| one.as_str() == name)?;
        Some(self.named.remove(place).1)
    }

    /// Fails if there are more arguments with names.
    pub fn no_names(&self, machine: &Machine, function: &str) -> Outcome<()> {
        match self.named.first() {
            Some((name, _)) => {
                let name = name.as_str();
                let message = format!("{function}() got an unexpected keyword argument '{name}'");
                Err(machine.type_error(message))
            }
            None => Ok(()),
        }
    }
}

/// Puts names in a sentence, like `'a', 'b', and 'c'`.
fn listed(names: &[&Rc<Text>]) -> String {
    let quoted = |name: &&Rc<Text>| format!("'{}'", name.as_str());
    match names {
        [] => String::new(),
        [one] => quoted(one),
        [one, two] => format!("{} and {}", quoted(one), quoted(two)),
        [first @ .., last] => {
            let first: Vec<String> = first.iter().map(quoted).collect();
            format!("{}, and {}", first.join(", "), quoted(last))
        }
    }
}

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
        names: Option<super::dict::SharedDict>,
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

    /// Makes an instance of a class.
    pub fn construct(&self, class: &Rc<Class>, mut given: Given) -> Outcome {
        if let Some(meta) = &class.meta
            && let Some(call) = meta.find_own(&self.names.call)
        {
            given.list.insert(0, Value::Class(class.clone()));
            return self.call(&call, given);
        }
        self.construct_plain(class, given)
    }

    pub fn construct_plain(&self, class: &Rc<Class>, given: Given) -> Outcome {
        if class.is_built_in {
            return self.make(class, given);
        }
        if let Some(Value::Set(abstract_methods)) = class.find_own(&self.names.abstract_methods)
            && !abstract_methods.items.borrow().is_empty()
        {
            let items = abstract_methods.items.borrow();
            let mut names: Vec<String> = Vec::new();
            for (name, _) in items.iter() {
                names.push(format!("'{}'", self.string(name)?));
            }
            names.sort_unstable();
            let plural = if names.len() == 1 { "" } else { "s" };
            return Err(self.type_error(format!(
                "Can't instantiate abstract class {} without an implementation for abstract method{plural} {}",
                class.name.as_str(),
                names.join(", ")
            )));
        }
        let init = class.find_own(&self.names.init);
        let made = if let Some(new) = class.find_own(&self.names.new) {
            let mut given = given.clone();
            given.list.insert(0, Value::Class(class.clone()));
            let new = match &new {
                Value::Wrapper(wrapper) => match &**wrapper {
                    Wrapper::Static(new) | Wrapper::ForClass(new) => new.clone(),
                    Wrapper::Property { .. } => new,
                },
                _ => new,
            };
            self.call(&new, given)?
        } else if init.is_some() && self.ignores_arguments(class) {
            self.make(class, Given::default())?
        } else {
            self.make(class, given.clone())?
        };
        if let Some(init) = init
            && self.class_of(&made).comes_from(class)
        {
            let init = self.bind(&init, &made)?;
            let result = self.call(&init, given)?;
            if !result.is_none() {
                let name = self.type_name(&result);
                let message = format!("__init__() should return None, not '{name}'");
                return Err(self.type_error(message));
            }
        }
        Ok(made)
    }

    /// Whether only `__init__` looks at the arguments.
    fn ignores_arguments(&self, class: &Rc<Class>) -> bool {
        let types = &self.types;
        let base = class.built_in();
        [&types.object, &types.list, &types.dict, &types.set]
            .iter()
            .any(|one| Rc::ptr_eq(one, base))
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

    /// Runs the body of a class, and makes the class. `named` are arguments like
    /// `metaclass`.
    pub fn build_class(&self, body: &Value, name: &Value, bases: Value, named: Value) -> Outcome {
        let Value::Function(body) = body else {
            return Err(self.type_error("a class needs a body"));
        };
        let Value::Text(name) = name else {
            return Err(self.type_error("a class needs a name"));
        };
        let mut options = self.names_of(&named)?;
        let bases = self.collect(&bases)?;
        let mut classes = Vec::new();
        for base in &bases {
            match base {
                Value::Class(class) => classes.push(class.clone()),
                _ => return Err(self.type_error(
                    "metaclass conflict: the metaclass of a derived class must be a (non-strict) \
                         subclass of the metaclasses of all its bases",
                )),
            }
        }
        let place = options
            .iter()
            .position(|(name, _)| name.as_str() == "metaclass");
        let mut meta = match place.map(|place| options.remove(place).1) {
            Some(Value::Class(class)) => Some(class),
            Some(function) => {
                let space = Value::dict(Dict::new());
                self.run_class_body(body, &space)?;
                let arguments = vec![Value::Text(name.clone()), Value::tuple(bases), space];
                return self.call_with(&function, arguments);
            }
            None => None,
        };
        for class in &classes {
            if let Some(other) = &class.meta
                && meta.as_ref().is_none_or(|meta| other.comes_from(meta))
            {
                meta = Some(other.clone());
            }
        }
        let meta = meta.filter(|meta| !Rc::ptr_eq(meta, &self.types.kind));
        let mut space = Value::dict(Dict::new());
        let bases = Value::tuple(bases);
        if let Some(meta) = &meta
            && let Some(prepare) = meta.find_own(&self.names.prepare)
        {
            let prepare = self.bind_for_class(&prepare, meta)?;
            let arguments = Given {
                list: vec![Value::Text(name.clone()), bases.clone()],
                named: options.clone(),
            };
            let prepared = self.call(&prepare, arguments)?;
            if let Value::Dict(_) = prepared.plain() {
                space = prepared;
            }
        }
        let cell = self.run_class_body(body, &space)?;
        let class = match meta {
            Some(meta) => {
                let given = Given {
                    list: vec![Value::Text(name.clone()), bases, space],
                    named: options,
                };
                self.construct(&meta, given)?
            }
            None => {
                let full_name = body.code.full_name.clone();
                let Value::Dict(space) = space else {
                    return Err(self.type_error("a class needs names"));
                };
                self.new_class(name, full_name, classes, &space, None, options)?
            }
        };
        if let Some(cell) = cell {
            *cell.borrow_mut() = class.clone();
        }
        Ok(class)
    }

    /// Puts the names of the class into `space`. Returns the cell that `super()` looks at.
    fn run_class_body(&self, body: &Rc<Function>, space: &Value) -> Outcome<Option<SharedCell>> {
        let Value::Dict(own) = space.plain() else {
            return Ok(None);
        };
        let names = &self.names;
        let module = body.globals.borrow().text(&names.name).cloned();
        let mut fields = own.borrow_mut();
        fields.set_text(&names.module, module.unwrap_or(Value::None));
        fields.set_text(&names.full_name, Value::Text(body.code.full_name.clone()));
        if let Some(documentation) = &body.code.documentation {
            fields.set_text(&names.documentation, Value::Text(documentation.clone()));
        }
        drop(fields);
        let mut slots = Vec::new();
        slots.resize_with(body.code.slots(), || Value::Missing);
        let mut frame = self.frame(body, slots, Some(own));
        frame.space = matches!(space, Value::Instance(_)).then(|| space.clone());
        self.deeper(|| self.run(&mut frame, None))?;
        let cells = &body.code.cells;
        let place = cells
            .iter()
            .position(|name| name.as_str() == super::scopes::CLASS);
        Ok(place.map(|place| frame.cells[place].clone()))
    }

    /// The entries of a dictionary as named arguments.
    pub fn names_of(&self, dict: &Value) -> Outcome<Vec<(Rc<Text>, Value)>> {
        let Value::Dict(dict) = dict else {
            return Ok(Vec::new());
        };
        let mut named = Vec::new();
        for (name, value) in dict.borrow().iter() {
            let Value::Text(name) = name.plain() else {
                return Err(self.type_error("keywords must be strings"));
            };
            named.push((name, value.clone()));
        }
        Ok(named)
    }

    pub fn new_class(
        &self,
        name: &Rc<Text>,
        full_name: Rc<Text>,
        mut bases: Vec<Rc<Class>>,
        space: &super::dict::SharedDict,
        meta: Option<Rc<Class>>,
        options: Vec<(Rc<Text>, Value)>,
    ) -> Outcome {
        if bases.is_empty() {
            bases.push(self.types.object.clone());
        }
        for base in &bases {
            let types = &self.types;
            let closed = [
                &types.bool,
                &types.none,
                &types.range,
                &types.function,
                &types.slice,
            ];
            if closed.iter().any(|one| Rc::ptr_eq(one, base)) {
                let name = base.name.as_str();
                let message = format!("type '{name}' is not an acceptable base type");
                return Err(self.type_error(message));
            }
        }
        let Some(order) = order_of(&bases) else {
            let names: Vec<&str> = bases.iter().map(|base| base.name.as_str()).collect();
            return Err(self.type_error(format!(
                "Cannot create a consistent method resolution order (MRO) for bases {}",
                names.join(", ")
            )));
        };
        let names = &self.names;
        let mut fields = space.borrow().copied();
        fields.remove_text(&names.full_name);
        // These always belong to the class, without saying so.
        for name in [&names.init_subclass, &names.class_item] {
            if let Some(function @ Value::Function(_)) = fields.text(name).cloned() {
                fields.set_text(name, Value::Wrapper(Rc::new(Wrapper::ForClass(function))));
            }
        }
        if fields.text(&names.eq).is_some() && fields.text(&names.hash).is_none() {
            fields.set_text(&names.hash, Value::None);
        }
        if fields.text(&names.documentation).is_none() {
            fields.set_text(&names.documentation, Value::None);
        }
        let fields = fields.shared();
        let mut class = Class {
            name: name.clone(),
            full_name,
            bases,
            order,
            fields: fields.clone(),
            meta,
            make: None,
            is_built_in: false,
            has_get_attribute: false,
            has_slots: false,
        };
        class.has_get_attribute = fields.borrow().text(&names.get_attribute).is_some()
            || class.order.iter().any(|class| class.has_get_attribute);
        class.has_slots = fields.borrow().text(&names.slots).is_some()
            && class
                .order
                .iter()
                .all(|class| class.has_slots || class.is_built_in);
        let class = Rc::new(class);
        let value = Value::Class(class.clone());
        let all: Vec<(Value, Value)> = {
            let fields = fields.borrow();
            let instances = fields
                .iter()
                .filter(|(_, one)| matches!(one, Value::Instance(_)));
            instances
                .map(|(name, one)| (name.clone(), one.clone()))
                .collect()
        };
        for (name, one) in all {
            self.call_own(&one, &names.set_name, vec![value.clone(), name])?;
        }
        let after = class.order.iter().filter(|class| !class.is_built_in);
        let found = after
            .filter_map(|class| class.fields.borrow().text(&names.init_subclass).cloned())
            .next();
        if let Some(function) = found {
            let function = self.bind_for_class(&function, &class)?;
            let given = Given {
                list: Vec::new(),
                named: options,
            };
            self.call(&function, given)?;
        } else if let Some((option, _)) = options.first() {
            return Err(self.type_error(format!(
                "{}.__init_subclass__() takes no keyword arguments ('{}')",
                name.as_str(),
                option.as_str()
            )));
        }
        Ok(value)
    }
}

/// Puts all classes in order, so that every one comes before those it is made from.
fn order_of(bases: &[Rc<Class>]) -> Option<Vec<Rc<Class>>> {
    let mut lists: Vec<Vec<Rc<Class>>> = Vec::new();
    for base in bases {
        lists.push(base.all().cloned().collect());
    }
    lists.push(bases.to_vec());
    let mut order = Vec::new();
    loop {
        lists.retain(|list| !list.is_empty());
        if lists.is_empty() {
            return Some(order);
        }
        let is_later = |class: &Rc<Class>| {
            lists
                .iter()
                .any(|list| list[1..].iter().any(|one| Rc::ptr_eq(one, class)))
        };
        let next = lists
            .iter()
            .map(|list| &list[0])
            .find(|class| !is_later(class))?
            .clone();
        for list in &mut lists {
            if Rc::ptr_eq(&list[0], &next) {
                list.remove(0);
            }
        }
        order.push(next);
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

//! The machine that runs programs, with everything that they share.

use crate::modules::files::OpenFile;
use crate::terminal::console::Console;
use crate::values::dict::{Dict, SharedDict};
use crate::values::text::Text;
use crate::values::types;
use crate::values::value::{
    Class, Given, Instance, Make, Module, Outcome, Trace, Value, ViewKind, Wrapper,
};
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

/// How deep calls can go, unless a program asks for more.
const DEEPEST: usize = 1000;
/// The stack that calls may use. Some of it has to stay for the last one.
pub const STACK: usize = 32 << 20;
const SPARE: usize = 1 << 20;

macro_rules! names {
    ($($field:ident = $text:literal,)*) => {
        /// Names that the machine itself looks for.
        pub struct Names { $(pub $field: Rc<Text>,)* }

        impl Names {
            fn new(texts: &mut Dict) -> Self {
                Self { $($field: intern(texts, $text),)* }
            }
        }
    };
}

names! {
    init = "__init__", new = "__new__", call = "__call__", class = "__class__", dict = "__dict__",
    name = "__name__", full_name = "__qualname__", module = "__module__", documentation = "__doc__",
    get_attribute = "__getattribute__", get_missing = "__getattr__", set_attribute = "__setattr__",
    delete_attribute = "__delattr__", get = "__get__", set = "__set__", delete = "__delete__",
    set_name = "__set_name__", init_subclass = "__init_subclass__", class_item = "__class_getitem__",
    prepare = "__prepare__", instance_check = "__instancecheck__", subclass_check = "__subclasscheck__",
    repr = "__repr__", str = "__str__", format = "__format__", bytes = "__bytes__",
    bool = "__bool__", len = "__len__", hash = "__hash__", index = "__index__", int = "__int__",
    float = "__float__", abs = "__abs__", round = "__round__", floor = "__floor__",
    ceil = "__ceil__", trunc = "__trunc__", length_hint = "__length_hint__", divmod = "__divmod__",
    iter = "__iter__", next = "__next__", reversed = "__reversed__", contains = "__contains__",
    get_item = "__getitem__", set_item = "__setitem__", delete_item = "__delitem__",
    missing = "__missing__", enter = "__enter__", exit = "__exit__",
    eq = "__eq__", ne = "__ne__", lt = "__lt__", le = "__le__", gt = "__gt__", ge = "__ge__",
    neg = "__neg__", pos = "__pos__", invert = "__invert__",
    args = "args", value = "value", cause = "__cause__", context = "__context__",
    suppress = "__suppress_context__", notes = "__notes__", annotations = "__annotations__",
    match_args = "__match_args__", all = "__all__", builtins = "__builtins__", file = "__file__",
    path = "__path__", main = "__main__", keys = "keys", slots = "__slots__", send = "send",
    abstract_methods = "__abstractmethods__", write = "write", flush = "flush",
}

macro_rules! types {
    ($object:ident = $object_name:literal, $($field:ident = $name:literal ($base:ident) $make:expr,)*) => {
        /// The classes that are built in.
        pub struct Types { pub $object: Rc<Class>, $(pub $field: Rc<Class>,)* }

        impl Types {
            fn new() -> Self {
                let $object = Class::new_built_in($object_name, &[], Some(types::object::make));
                $(let $field = Class::new_built_in($name, &[&$base], $make);)*
                Self { $object, $($field,)* }
            }

            pub fn all(&self) -> Vec<&Rc<Class>> {
                vec![&self.$object, $(&self.$field,)*]
            }
        }
    };
}

types! {
    object = "object",
    kind = "type" (object) Some(types::class::make),
    none = "NoneType" (object) None,
    not_implemented = "NotImplementedType" (object) None,
    dots = "ellipsis" (object) None,
    int = "int" (object) Some(types::int::make),
    bool = "bool" (int) Some(types::int::make_bool),
    float = "float" (object) Some(types::float::make),
    text = "str" (object) Some(types::text::make),
    bytes = "bytes" (object) Some(types::bytes::make),
    list = "list" (object) Some(types::list::make),
    tuple = "tuple" (object) Some(types::list::make_tuple),
    dict = "dict" (object) Some(types::dict::make),
    set = "set" (object) Some(types::set::make),
    frozen_set = "frozenset" (object) Some(types::set::make_frozen),
    range = "range" (object) Some(types::iterators::make_range),
    slice = "slice" (object) Some(types::iterators::make_slice),
    keys = "dict_keys" (object) None,
    values = "dict_values" (object) None,
    items = "dict_items" (object) None,
    iterator = "iterator" (object) None,
    enumerate = "enumerate" (object) Some(types::iterators::make_enumerate),
    zip = "zip" (object) Some(types::iterators::make_zip),
    map = "map" (object) Some(types::iterators::make_map),
    filter = "filter" (object) Some(types::iterators::make_filter),
    reversed = "reversed" (object) Some(types::iterators::make_reversed),
    generator = "generator" (object) None,
    function = "function" (object) None,
    native = "builtin_function_or_method" (object) None,
    method = "method" (object) None,
    module = "module" (object) Some(types::object::make_module),
    property = "property" (object) Some(types::class::make_property),
    static_method = "staticmethod" (object) Some(types::class::make_static),
    class_method = "classmethod" (object) Some(types::class::make_for_class),
    super_class = "super" (object) Some(types::class::make_super),
    file = "TextIOWrapper" (object) None,
    opaque = "opaque" (object) None,
    base_exception = "BaseException" (object) Some(types::error::make),
}

pub struct Machine {
    pub types: Types,
    pub names: Names,
    errors: BTreeMap<&'static str, Rc<Class>>,
    pub builtins: SharedDict,
    /// Modules that someone has imported, by their names.
    pub modules: SharedDict,
    /// Every name exists only once, which makes comparing them fast.
    texts: RefCell<Dict>,
    pub depth: Cell<usize>,
    pub deepest: Cell<usize>,
    /// Where the stack of the thread starts, at its high end.
    pub stack_start: Cell<usize>,
    /// Exceptions that are being handled, with the newest last.
    pub handled: RefCell<Vec<Value>>,
    /// What the program has printed, but the terminal has not got yet.
    pub output: RefCell<String>,
    /// Lists and others that are being shown, in case that they contain themselves.
    pub showing: RefCell<Vec<usize>>,
    pub sources: RefCell<BTreeMap<Rc<str>, Rc<str>>>,
    pub arguments: RefCell<Vec<Value>>,
    /// Counts classes, for things that remember where they found something.
    /// Files that have to be on the disk when the program ends.
    pub files: RefCell<Vec<Weak<OpenFile>>>,
    /// The names of the module whose code runs now.
    pub globals: RefCell<SharedDict>,
    pub console: RefCell<Console>,
}

fn intern(texts: &mut Dict, text: &str) -> Rc<Text> {
    let text = Rc::new(Text::new(text));
    if let Some(place) = texts.find_text(&text)
        && let Some(Value::Text(known)) = texts.value(place)
    {
        return known.clone();
    }
    texts.insert(
        text.hash(),
        Value::Text(text.clone()),
        Value::Text(text.clone()),
    );
    text
}

impl Class {
    pub fn new_built_in(name: &str, bases: &[&Rc<Class>], make: Option<Make>) -> Rc<Self> {
        let name = Rc::new(Text::new(name));
        let bases: Vec<Rc<Class>> = bases.iter().map(|&base| base.clone()).collect();
        let mut order = Vec::new();
        if let Some(base) = bases.first() {
            order.push(base.clone());
            order.extend(base.order.iter().cloned());
        }
        Rc::new(Self {
            full_name: name.clone(),
            name,
            bases,
            order,
            fields: Dict::new().shared(),
            meta: None,
            make,
            is_built_in: true,
            has_get_attribute: false,
            has_slots: false,
        })
    }
}

fn error_field(error: &Value, name: &Rc<Text>) -> Option<Value> {
    match error {
        Value::Instance(instance) => instance.field(name),
        _ => None,
    }
}

impl Machine {
    pub fn new() -> Self {
        let mut texts = Dict::new();
        let names = Names::new(&mut texts);
        let types = Types::new();
        let errors = types::error::classes(&types.base_exception);
        let machine = Self {
            types,
            names,
            errors,
            builtins: Dict::new().shared(),
            modules: Dict::new().shared(),
            texts: RefCell::new(texts),
            depth: Cell::new(0),
            deepest: Cell::new(DEEPEST),
            stack_start: Cell::new(0),
            handled: RefCell::new(Vec::new()),
            output: RefCell::new(String::new()),
            showing: RefCell::new(Vec::new()),
            sources: RefCell::new(BTreeMap::new()),
            arguments: RefCell::new(Vec::new()),
            files: RefCell::new(Vec::new()),
            globals: RefCell::new(Dict::new().shared()),
            console: RefCell::new(Console::default()),
        };
        types::prepare(&machine);
        super::builtins::prepare(&machine);
        machine
    }

    /// The one text for a name.
    pub fn text(&self, text: &str) -> Rc<Text> {
        intern(&mut self.texts.borrow_mut(), text)
    }

    pub fn error_class(&self, name: &str) -> Rc<Class> {
        let found = self.errors.get(name);
        found.unwrap_or(&self.types.base_exception).clone()
    }

    pub fn error_classes(&self) -> impl Iterator<Item = &Rc<Class>> {
        self.errors.values()
    }

    /// An exception with a message.
    pub fn error(&self, class: &str, message: impl Into<Text>) -> Value {
        self.error_with(class, vec![Value::text(message)])
    }

    pub fn error_with(&self, class: &str, arguments: Vec<Value>) -> Value {
        let given = Given {
            list: arguments,
            named: Vec::new(),
        };
        types::error::make(self, &self.error_class(class), given).unwrap_or_else(|error| error)
    }

    pub fn type_error(&self, message: impl Into<Text>) -> Value {
        self.error("TypeError", message)
    }

    pub fn value_error(&self, message: impl Into<Text>) -> Value {
        self.error("ValueError", message)
    }

    /// Whether an exception is of one of the built-in classes.
    pub fn is_error(&self, error: &Value, class: &str) -> bool {
        let class = self.error_class(class);
        matches!(error, Value::Instance(error) if error.class.borrow().comes_from(&class))
    }

    pub fn class_of(&self, value: &Value) -> Rc<Class> {
        let types = &self.types;
        match value {
            Value::Missing | Value::None => &types.none,
            Value::NotImplemented => &types.not_implemented,
            Value::Dots => &types.dots,
            Value::Bool(_) => &types.bool,
            Value::Int(_) | Value::Big(_) => &types.int,
            Value::Float(_) => &types.float,
            Value::Text(_) => &types.text,
            Value::Bytes(_) => &types.bytes,
            Value::List(_) => &types.list,
            Value::Tuple(_) => &types.tuple,
            Value::Dict(_) => &types.dict,
            Value::Set(set) if set.is_frozen => &types.frozen_set,
            Value::Set(_) => &types.set,
            Value::Range(_) => &types.range,
            Value::Slice(_) => &types.slice,
            Value::View(view) => match view.kind {
                ViewKind::Keys => &types.keys,
                ViewKind::Values => &types.values,
                ViewKind::Items => &types.items,
            },
            Value::Iterator(iterator) => match iterator.name {
                "enumerate" => &types.enumerate,
                "zip" => &types.zip,
                "map" => &types.map,
                "filter" => &types.filter,
                "reversed" => &types.reversed,
                _ => &types.iterator,
            },
            Value::Generator(_) => &types.generator,
            Value::Function(_) => &types.function,
            Value::Native(_) => &types.native,
            Value::Method(_) => &types.method,
            Value::Class(class) => class.meta.as_ref().unwrap_or(&types.kind),
            Value::Instance(instance) => return instance.class.borrow().clone(),
            Value::Module(_) => &types.module,
            Value::Wrapper(wrapper) => match **wrapper {
                Wrapper::Static(_) => &types.static_method,
                Wrapper::ForClass(_) => &types.class_method,
                Wrapper::Property { .. } => &types.property,
            },
            Value::Super(_) => &types.super_class,
            Value::File(_) => &types.file,
            Value::Opaque(_) => &types.opaque,
        }
        .clone()
    }

    /// What `type(value).__name__` is.
    pub fn type_name(&self, value: &Value) -> String {
        self.class_of(value).name.as_str().into()
    }

    /// Runs something that can call itself again, but not without an end.
    pub fn deeper<T>(&self, action: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
        let depth = self.depth.get();
        let marker = 0u8;
        let used = self
            .stack_start
            .get()
            .saturating_sub(&raw const marker as usize);
        if depth >= self.deepest.get() || used > STACK - SPARE {
            return Err(self.error("RecursionError", "maximum recursion depth exceeded"));
        }
        self.depth.set(depth + 1);
        let result = action();
        self.depth.set(depth);
        result
    }

    /// Shows text in the terminal, one line at a time.
    pub fn write(&self, text: &str) {
        let mut output = self.output.borrow_mut();
        output.push_str(text);
        if text.contains('\n') || output.len() > 4096 {
            uno::print!("{output}");
            output.clear();
        }
    }

    pub fn flush(&self) {
        let mut output = self.output.borrow_mut();
        if !output.is_empty() {
            uno::print!("{output}");
            output.clear();
        }
    }

    /// A module that is made by the machine, not from a file.
    pub fn new_module(&self, name: &str) -> Rc<Module> {
        let module = Rc::new(Module {
            name: self.text(name),
            fields: Dict::new().shared(),
        });
        let mut fields = module.fields.borrow_mut();
        fields.set_text(&self.names.name, Value::Text(module.name.clone()));
        fields.set_text(&self.names.documentation, Value::None);
        drop(fields);
        module
    }

    pub fn remember_file(&self, file: &Rc<OpenFile>) {
        let mut files = self.files.borrow_mut();
        files.retain(|file| file.strong_count() > 0);
        files.push(Rc::downgrade(file));
    }

    /// Writes everything that waits, before the program ends.
    pub fn finish(&self) {
        self.flush();
        for file in self.files.borrow().iter().filter_map(Weak::upgrade) {
            let _ = file.save();
        }
    }

    /// Shows an exception, with the way to it.
    pub fn describe_error(&self, error: &Value) -> String {
        let mut text = String::new();
        self.add_error(error, &mut text, 0);
        text
    }

    fn add_error(&self, error: &Value, text: &mut String, depth: usize) {
        let Value::Instance(instance) = error else {
            return;
        };
        let field = |name| instance.fields.borrow().text(name).cloned();
        let cause = field(&self.names.cause).filter(|cause| !cause.is_none());
        let is_hidden = matches!(field(&self.names.suppress), Some(Value::Bool(true)));
        let context = field(&self.names.context).filter(|_| !is_hidden);
        let has_cause = cause.is_some();
        if depth < 10
            && let Some(before) = cause.or(context).filter(|before| !before.is_none())
        {
            self.add_error(&before, text, depth + 1);
            text.push_str(if has_cause {
                "\nThe above exception was the direct cause of the following exception:\n\n"
            } else {
                "\nDuring handling of the above exception, another exception occurred:\n\n"
            });
        }
        let trace = instance.trace.borrow();
        if !trace.is_empty() {
            text.push_str("Traceback (most recent call last):\n");
        }
        let mut same = 0;
        let mut before: Option<&Trace> = None;
        for step in trace.iter().rev() {
            let is_same =
                before.is_some_and(|before| before.line == step.line && before.file == step.file);
            same = if is_same { same + 1 } else { 0 };
            before = Some(step);
            if same > 2 {
                continue;
            }
            text.push_str(&format!(
                "  File \"{}\", line {}, in {}\n",
                step.file,
                step.line,
                step.name.as_str()
            ));
            let sources = self.sources.borrow();
            let line = sources
                .get(&step.file)
                .and_then(|source| source.lines().nth(step.line.saturating_sub(1) as usize));
            if let Some(line) = line {
                text.push_str(&format!("    {}\n", line.trim()));
            }
        }
        if let (Some(Value::Int(line)), Some(Value::Text(file))) = (
            error_field(error, &self.text("lineno")),
            error_field(error, &self.text("filename")),
        ) {
            // The program does not even run.
            text.push_str(&format!("  File \"{}\", line {line}\n", file.as_str()));
            let sources = self.sources.borrow();
            let source = sources.get(file.as_str());
            if let Some(line) = source.and_then(|source| source.lines().nth(line as usize - 1)) {
                text.push_str(&format!("    {}\n", line.trim()));
            }
        }
        text.push_str(&self.error_line(error));
        text.push('\n');
        if let Some(notes) = field(&self.names.notes)
            && let Ok(notes) = self.collect(&notes)
        {
            for note in notes {
                text.push_str(&self.string(&note).unwrap_or_default());
                text.push('\n');
            }
        }
    }

    /// The class of an exception, and its message.
    pub fn error_line(&self, error: &Value) -> String {
        let class = self.class_of(error);
        let module = class.fields.borrow().text(&self.names.module).cloned();
        let mut name = String::from(class.full_name.as_str());
        if let Some(Value::Text(module)) = module
            && !class.is_built_in
            && module.as_str() != "__main__"
        {
            name = format!("{}.{name}", module.as_str());
        }
        // The place of a syntax error has lines of its own.
        let own = match error {
            Value::Instance(own) if self.is_error(error, "SyntaxError") => own
                .field(&self.text("msg"))
                .filter(|message| !message.is_none()),
            _ => None,
        };
        let message = match self.string(own.as_ref().unwrap_or(error)) {
            Ok(message) => message,
            Err(_) => "<exception str() failed>".into(),
        };
        if message.is_empty() {
            name
        } else {
            format!("{name}: {message}")
        }
    }
}

impl Instance {
    pub fn new(class: Rc<Class>) -> Self {
        Self {
            class: RefCell::new(class),
            fields: Dict::new().shared(),
            inner: RefCell::new(Value::Missing),
            trace: RefCell::new(Vec::new()),
        }
    }

    pub fn field(&self, name: &Rc<Text>) -> Option<Value> {
        self.fields.borrow().text(name).cloned()
    }

    pub fn set_field(&self, name: &Rc<Text>, value: Value) {
        self.fields.borrow_mut().set_text(name, value);
    }
}

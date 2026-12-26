//! Makes classes, and instances of them.

use crate::running::machine::Machine;
use crate::values::dict::Dict;
use crate::values::text::Text;
use crate::values::value::{Class, Function, Given, Outcome, SharedCell, Value, Wrapper};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// Puts all classes in order, so that every one comes before those it is made from.
pub(super) fn order_of(bases: &[Rc<Class>]) -> Option<Vec<Rc<Class>>> {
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

impl Machine {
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
    pub(super) fn ignores_arguments(&self, class: &Rc<Class>) -> bool {
        let types = &self.types;
        let base = class.built_in();
        [&types.object, &types.list, &types.dict, &types.set]
            .iter()
            .any(|one| Rc::ptr_eq(one, base))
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
    pub(super) fn run_class_body(
        &self,
        body: &Rc<Function>,
        space: &Value,
    ) -> Outcome<Option<SharedCell>> {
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
            .position(|name| name.as_str() == crate::reading::scopes::CLASS);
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
        space: &crate::values::dict::SharedDict,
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

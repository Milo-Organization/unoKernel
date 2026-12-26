//! Changes and deletes attributes.

use crate::running::machine::Machine;
use crate::values::text::Text;
use crate::values::value::{Class, Outcome, Value, Wrapper};
use alloc::format;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

impl Machine {
    pub fn set_attribute(&self, object: &Value, name: &Rc<Text>, value: Value) -> Outcome<()> {
        if let Value::Instance(instance) = object {
            let class = instance.class.borrow().clone();
            if let Some(function) = class.find_own(&self.names.set_attribute) {
                let arguments = vec![object.clone(), Value::Text(name.clone()), value];
                self.deeper(|| self.call_with(&function, arguments))?;
                return Ok(());
            }
        }
        self.set_plain_attribute(object, name, value)
    }

    /// Like `object.__setattr__`.
    pub(super) fn no_dictionary(&self, object: &Value, name: &Rc<Text>) -> Value {
        let (class, name) = (self.type_name(object), name.as_str());
        let message = format!(
            "'{class}' object has no attribute '{name}' and no __dict__ for setting new attributes"
        );
        self.error("AttributeError", message)
    }

    /// Whether `__slots__` has a name.
    pub(super) fn has_slot(&self, class: &Rc<Class>, name: &Rc<Text>) -> Outcome<bool> {
        for class in class.all() {
            let slots = class.fields.borrow().text(&self.names.slots).cloned();
            let found = match slots {
                None => false,
                Some(Value::Text(slot)) => slot == *name,
                Some(slots) => self.contains(&slots, &Value::Text(name.clone()))?,
            };
            if found || name.as_str() == "__dict__" {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn set_plain_attribute(
        &self,
        object: &Value,
        name: &Rc<Text>,
        value: Value,
    ) -> Outcome<()> {
        match object {
            Value::Instance(instance) => {
                let class = instance.class.borrow().clone();
                if let Some(found) = class.find(name)
                    && self.comes_first(&found)
                {
                    return self.set_through(&found, object, name, value);
                }
                if **name == *self.names.class
                    && let Value::Class(class) = value
                {
                    *instance.class.borrow_mut() = class;
                    return Ok(());
                }
                if Rc::ptr_eq(&class, &self.types.object) {
                    return Err(self.no_dictionary(object, name));
                }
                if **name == *self.names.dict
                    && let Value::Dict(dict) = &value
                {
                    let copy = dict.borrow().copied();
                    *instance.fields.borrow_mut() = copy;
                    return Ok(());
                }
                if class.has_slots && !self.has_slot(&class, name)? {
                    return Err(self.no_dictionary(object, name));
                }
                instance.set_field(name, value);
            }
            Value::Class(class) if !class.is_built_in => {
                if let Some(found) = class.meta.as_ref().and_then(|meta| meta.find(name))
                    && self.comes_first(&found)
                {
                    return self.set_through(&found, object, name, value);
                }
                class.fields.borrow_mut().set_text(name, value);
            }
            Value::Class(class) => {
                let class = class.name.as_str();
                let name = name.as_str();
                let message = format!("cannot set '{name}' attribute of immutable type '{class}'");
                return Err(self.type_error(message));
            }
            Value::Module(module) => module.fields.borrow_mut().set_text(name, value),
            Value::Function(function) => {
                if name.as_str() == "__defaults__" {
                    let all = if value.is_none() {
                        Vec::new()
                    } else {
                        self.collect(&value)?
                    };
                    *function.defaults.borrow_mut() = Rc::new(all);
                    return Ok(());
                }
                function.fields.borrow_mut().set_text(name, value);
            }
            Value::Wrapper(wrapper) => match &**wrapper {
                Wrapper::Static(value_in)
                | Wrapper::ForClass(value_in)
                | Wrapper::Property { get: value_in, .. } => {
                    return self.set_plain_attribute(value_in, name, value);
                }
            },
            _ => return Err(self.no_dictionary(object, name)),
        }
        Ok(())
    }

    pub(super) fn set_through(
        &self,
        found: &Value,
        object: &Value,
        name: &Rc<Text>,
        value: Value,
    ) -> Outcome<()> {
        if let Value::Wrapper(wrapper) = found
            && let Wrapper::Property { set, .. } = &**wrapper
        {
            if set.is_none() {
                return Err(self.no_way(object, name, "setter"));
            }
            self.deeper(|| self.call_with(set, vec![object.clone(), value]))?;
            return Ok(());
        }
        let arguments = vec![object.clone(), value];
        match self.call_own(found, &self.names.set, arguments)? {
            Some(_) => Ok(()),
            None => Err(self.no_attribute(object, name)),
        }
    }

    pub(super) fn no_way(&self, object: &Value, name: &Rc<Text>, what: &str) -> Value {
        let class = self.type_name(object);
        let name = name.as_str();
        let message = format!("property '{name}' of '{class}' object has no {what}");
        self.error("AttributeError", message)
    }

    pub fn delete_attribute(&self, object: &Value, name: &Rc<Text>) -> Outcome<()> {
        let arguments = vec![Value::Text(name.clone())];
        if let Value::Instance(_) = object
            && self
                .call_own(object, &self.names.delete_attribute, arguments)?
                .is_some()
        {
            return Ok(());
        }
        self.delete_plain_attribute(object, name)
    }

    pub fn delete_plain_attribute(&self, object: &Value, name: &Rc<Text>) -> Outcome<()> {
        let fields = match object {
            Value::Instance(instance) => {
                let found = instance.class.borrow().find(name);
                if let Some(found) = found
                    && self.comes_first(&found)
                {
                    if let Value::Wrapper(wrapper) = &found
                        && let Wrapper::Property { delete, .. } = &**wrapper
                    {
                        if delete.is_none() {
                            return Err(self.no_way(object, name, "deleter"));
                        }
                        self.call_with(delete, vec![object.clone()])?;
                        return Ok(());
                    }
                    self.call_own(&found, &self.names.delete, vec![object.clone()])?;
                    return Ok(());
                }
                &instance.fields
            }
            Value::Class(class) if !class.is_built_in => &class.fields,
            Value::Module(module) => &module.fields,
            Value::Function(function) => &function.fields,
            _ => return Err(self.no_attribute(object, name)),
        };
        let removed = fields.borrow_mut().remove_text(name);
        match removed {
            Some(_) => Ok(()),
            None => Err(self.no_attribute(object, name)),
        }
    }
}

//! Looks things up in objects, classes and modules.

mod change;
mod find;

use super::machine::Machine;
use crate::values::text::Text;
use crate::values::value::{Outcome, Takes, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::vec;

impl Machine {
    pub fn attribute(&self, object: &Value, name: &Rc<Text>) -> Outcome {
        if let Some(found) = self.find_attribute(object, name)? {
            return Ok(found);
        }
        Err(self.no_attribute(object, name))
    }

    fn no_attribute(&self, object: &Value, name: &Rc<Text>) -> Value {
        let name = name.as_str();
        let message = match object {
            Value::Module(module) => {
                format!(
                    "module '{}' has no attribute '{name}'",
                    module.name.as_str()
                )
            }
            Value::Class(class) => {
                format!(
                    "type object '{}' has no attribute '{name}'",
                    class.name.as_str()
                )
            }
            Value::Super(_) => format!("'super' object has no attribute '{name}'"),
            _ => format!(
                "'{}' object has no attribute '{name}'",
                self.type_name(object)
            ),
        };
        self.error("AttributeError", message)
    }

    /// Finds a method to call at once. The second value goes before the arguments, if
    /// there is one.
    pub fn method(&self, object: &Value, name: &Rc<Text>) -> Outcome<(Value, Value)> {
        match object {
            Value::Instance(instance) => {
                let class = instance.class.borrow().clone();
                if !class.has_get_attribute
                    && let Some(found @ Value::Function(_)) = class.find(name)
                    && instance.fields.borrow().find_text(name).is_none()
                {
                    return Ok((found, object.clone()));
                }
            }
            Value::Module(_) | Value::Class(_) | Value::Super(_) | Value::Function(_) => {}
            _ => {
                if let Some(found @ Value::Native(_)) = self.class_of(object).find(name)
                    && let Value::Native(native) = &found
                    && native.takes != Takes::Arguments
                {
                    return Ok((found, object.clone()));
                }
            }
        }
        Ok((self.attribute(object, name)?, Value::Missing))
    }

    /// Whether a value belongs to a class, or to one of those in a tuple.
    pub fn is_instance(&self, value: &Value, class: &Value) -> Outcome<bool> {
        match class {
            Value::Tuple(all) => {
                for one in &**all {
                    if self.is_instance(value, one)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Value::Class(wanted) => {
                if self.class_of(value).comes_from(wanted) {
                    return Ok(true);
                }
                let arguments = vec![value.clone()];
                match self.call_own(class, &self.names.instance_check, arguments)? {
                    Some(answer) => self.truth(&answer),
                    None => Ok(false),
                }
            }
            Value::None => Ok(value.is_none()),
            _ => match self.call_own(class, &self.names.instance_check, vec![value.clone()])? {
                Some(answer) => self.truth(&answer),
                None => Err(self
                    .type_error("isinstance() arg 2 must be a type, a tuple of types, or a union")),
            },
        }
    }

    pub fn is_subclass(&self, class: &Value, wanted: &Value) -> Outcome<bool> {
        let Value::Class(own) = class else {
            return Err(self.type_error("issubclass() arg 1 must be a class"));
        };
        match wanted {
            Value::Tuple(all) => {
                for one in &**all {
                    if self.is_subclass(class, one)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Value::Class(wanted_class) => {
                if own.comes_from(wanted_class) {
                    return Ok(true);
                }
                let arguments = vec![class.clone()];
                match self.call_own(wanted, &self.names.subclass_check, arguments)? {
                    Some(answer) => self.truth(&answer),
                    None => Ok(false),
                }
            }
            _ => Err(self.type_error("issubclass() arg 2 must be a class or a tuple of classes")),
        }
    }
}

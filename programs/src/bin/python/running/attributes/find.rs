//! Finds attributes.

use crate::running::machine::Machine;
use crate::values::text::Text;
use crate::values::value::{Class, Instance, Outcome, Super, Takes, Value, Wrapper};
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

impl Machine {
    /// Returns nothing if it is not there.
    pub fn find_attribute(&self, object: &Value, name: &Rc<Text>) -> Outcome<Option<Value>> {
        let Value::Instance(instance) = object else {
            return self.plain_attribute(object, name);
        };
        let class = instance.class.borrow().clone();
        let found = if class.has_get_attribute
            && let Some(function) = class.find_own(&self.names.get_attribute)
        {
            let arguments = vec![object.clone(), Value::Text(name.clone())];
            match self.deeper(|| self.call_with(&function, arguments)) {
                Ok(value) => return Ok(Some(value)),
                Err(error) if self.is_error(&error, "AttributeError") => Err(error),
                Err(error) => return Err(error),
            }
        } else {
            match self.instance_attribute(object, instance, &class, name) {
                Err(error) if self.is_error(&error, "AttributeError") => Err(error),
                other => other,
            }
        };
        if let Ok(Some(found)) = found {
            return Ok(Some(found));
        }
        let Some(function) = class.find_own(&self.names.get_missing) else {
            return found;
        };
        let arguments = vec![object.clone(), Value::Text(name.clone())];
        match self.deeper(|| self.call_with(&function, arguments)) {
            Ok(value) => Ok(Some(value)),
            Err(error) => Err(error),
        }
    }

    /// Like `object.__getattribute__`.
    pub fn instance_attribute(
        &self,
        object: &Value,
        instance: &Rc<Instance>,
        class: &Rc<Class>,
        name: &Rc<Text>,
    ) -> Outcome<Option<Value>> {
        let found = class.find(name);
        if let Some(found) = &found
            && self.comes_first(found)
        {
            return self.bind(found, object).map(Some);
        }
        if let Some(value) = instance.field(name) {
            return Ok(Some(value));
        }
        if let Some(found) = found {
            return self.bind(&found, object).map(Some);
        }
        let names = &self.names;
        Ok(match name {
            _ if **name == *names.class => Some(Value::Class(class.clone())),
            _ if **name == *names.dict => Some(Value::Dict(instance.fields.clone())),
            _ if !class.comes_from(&self.types.base_exception) => {
                match object.inner() {
                    // Like `real` of a number.
                    Some(inner) => self.plain_attribute(&inner, name)?,
                    None => None,
                }
            }
            _ => match name.as_str() {
                "__cause__" | "__context__" | "__traceback__" => Some(Value::None),
                "__suppress_context__" => Some(Value::Bool(false)),
                _ => None,
            },
        })
    }

    /// Whether something in a class goes before the fields of an instance.
    pub(super) fn comes_first(&self, value: &Value) -> bool {
        match value {
            Value::Wrapper(wrapper) => matches!(**wrapper, Wrapper::Property { .. }),
            Value::Instance(instance) => {
                let class = instance.class.borrow();
                class.find_own(&self.names.set).is_some()
                    || class.find_own(&self.names.delete).is_some()
            }
            _ => false,
        }
    }

    /// What someone gets who takes a value from the class of an object.
    pub fn bind(&self, value: &Value, object: &Value) -> Outcome {
        Ok(match value {
            Value::Function(_) => Value::method(object.clone(), value.clone()),
            Value::Native(native) => match native.takes {
                Takes::Arguments => value.clone(),
                Takes::Object => Value::method(object.clone(), value.clone()),
                Takes::Inner => Value::method(object.plain(), value.clone()),
            },
            Value::Wrapper(wrapper) => match &**wrapper {
                Wrapper::Static(value) => value.clone(),
                Wrapper::ForClass(value) => {
                    Value::method(Value::Class(self.class_of(object)), value.clone())
                }
                Wrapper::Property { get, .. } => {
                    if get.is_none() {
                        return Err(self.error("AttributeError", "property has no getter"));
                    }
                    self.deeper(|| self.call_with(get, vec![object.clone()]))?
                }
            },
            Value::Instance(_) => {
                let class = Value::Class(self.class_of(object));
                let arguments = vec![object.clone(), class];
                let found = self.call_own(value, &self.names.get, arguments)?;
                found.unwrap_or_else(|| value.clone())
            }
            _ => value.clone(),
        })
    }

    /// What someone gets who takes a value from the class itself.
    pub fn bind_for_class(&self, value: &Value, class: &Rc<Class>) -> Outcome {
        Ok(match value {
            Value::Wrapper(wrapper) => match &**wrapper {
                Wrapper::Static(value) => value.clone(),
                Wrapper::ForClass(value) => {
                    Value::method(Value::Class(class.clone()), value.clone())
                }
                Wrapper::Property { .. } => value.clone(),
            },
            Value::Instance(_) => {
                let arguments = vec![Value::None, Value::Class(class.clone())];
                let found = self.call_own(value, &self.names.get, arguments)?;
                found.unwrap_or_else(|| value.clone())
            }
            _ => value.clone(),
        })
    }

    /// Works out annotations. Those that do not work, stay texts.
    pub(super) fn annotations(
        &self,
        texts: &[(Rc<Text>, Rc<Text>)],
        globals: &crate::values::dict::SharedDict,
    ) -> Value {
        let mut result = crate::values::dict::Dict::new();
        for (name, text) in texts {
            let value = self.evaluate(text.as_str(), globals, None);
            result.set_text(name, value.unwrap_or_else(|_| Value::Text(text.clone())));
        }
        Value::dict(result)
    }

    pub(super) fn class_annotations(&self, class: &Class) -> Option<Value> {
        let fields = class.fields.borrow();
        let own = fields.text(&self.names.annotations).cloned();
        let module = fields.text(&self.names.module).and_then(Value::as_text);
        drop(fields);
        let Some(Value::Dict(own)) = own else {
            return None;
        };
        let texts: Vec<_> = own
            .borrow()
            .iter()
            .filter_map(|(name, text)| Some((name.as_text()?, text.as_text()?)))
            .collect();
        let module = self.modules.borrow().text(&module?).cloned();
        let Some(Value::Module(module)) = module else {
            return None;
        };
        Some(self.annotations(&texts, &module.fields))
    }

    pub(super) fn class_attribute(
        &self,
        class: &Rc<Class>,
        name: &Rc<Text>,
    ) -> Outcome<Option<Value>> {
        let names = &self.names;
        let is_own = |one: &Rc<Text>| **one == **name;
        let special = if is_own(&names.name) {
            Some(Value::Text(class.name.clone()))
        } else if is_own(&names.full_name) {
            Some(Value::Text(class.full_name.clone()))
        } else if is_own(&names.class) {
            Some(Value::Class(self.class_of(&Value::Class(class.clone()))))
        } else if is_own(&names.dict) {
            Some(Value::dict(class.fields.borrow().copied()))
        } else {
            match name.as_str() {
                "__mro__" => {
                    let all = class.all().map(|class| Value::Class(class.clone()));
                    Some(Value::tuple(all.collect()))
                }
                "__bases__" => {
                    let all = class.bases.iter().map(|class| Value::Class(class.clone()));
                    Some(Value::tuple(all.collect()))
                }
                "__module__" if class.is_built_in => Some("builtins".into()),
                "__annotations__" => self.class_annotations(class),
                _ => None,
            }
        };
        if special.is_some() {
            return Ok(special);
        }
        let own = Value::Class(class.clone());
        let kind = class.meta.as_ref().unwrap_or(&self.types.kind);
        let from_kind = kind.find(name);
        if let Some(found) = &from_kind
            && self.comes_first(found)
        {
            return self.bind(found, &own).map(Some);
        }
        if let Some(found) = class.find(name) {
            return self.bind_for_class(&found, class).map(Some);
        }
        if let Some(found) = from_kind {
            return self.bind(&found, &own).map(Some);
        }
        if let Some(value) =
            self.call_own(&own, &names.get_missing, vec![Value::Text(name.clone())])?
        {
            return Ok(Some(value));
        }
        Ok(None)
    }

    pub(super) fn plain_attribute(
        &self,
        object: &Value,
        name: &Rc<Text>,
    ) -> Outcome<Option<Value>> {
        let names = &self.names;
        match object {
            Value::Class(class) => return self.class_attribute(class, name),
            Value::Module(module) => {
                if let Some(value) = module.fields.borrow().text(name) {
                    return Ok(Some(value.clone()));
                }
                if **name == *names.dict {
                    return Ok(Some(Value::Dict(module.fields.clone())));
                }
                let missing = module.fields.borrow().text(&names.get_missing).cloned();
                if let Some(function) = missing {
                    let arguments = vec![Value::Text(name.clone())];
                    return self.call_with(&function, arguments).map(Some);
                }
            }
            Value::Super(parent) => return self.super_attribute(parent, name),
            Value::Function(function) => {
                if let Some(value) = function.fields.borrow().text(name) {
                    return Ok(Some(value.clone()));
                }
                let found = match name.as_str() {
                    "__name__" => Value::Text(function.code.name.clone()),
                    "__qualname__" => Value::Text(function.code.full_name.clone()),
                    "__doc__" => function
                        .code
                        .documentation
                        .clone()
                        .map_or(Value::None, Value::Text),
                    "__dict__" => Value::Dict(function.fields.clone()),
                    "__module__" => {
                        let globals = function.globals.borrow();
                        globals.text(&names.name).cloned().unwrap_or(Value::None)
                    }
                    "__globals__" => Value::Dict(function.globals.clone()),
                    "__defaults__" => match &**function.defaults.borrow() {
                        all if all.is_empty() => Value::None,
                        all => Value::tuple(all.clone()),
                    },
                    "__kwdefaults__" => Value::Dict(function.named_defaults.clone()),
                    "__annotations__" => {
                        let annotations =
                            self.annotations(&function.code.annotations, &function.globals);
                        function
                            .fields
                            .borrow_mut()
                            .set_text(name, annotations.clone());
                        annotations
                    }
                    // How `inspect` and others see the parameters.
                    "__parameters__" => {
                        let code = &function.code;
                        let known = &code.locals[..code.positional + code.named_only];
                        Value::tuple(known.iter().map(|name| Value::Text(name.clone())).collect())
                    }
                    _ => Value::Missing,
                };
                if !found.is_missing() {
                    return Ok(Some(found));
                }
            }
            Value::Method(method) => match name.as_str() {
                "__self__" => return Ok(Some(method.object.clone())),
                "__func__" => return Ok(Some(method.function.clone())),
                _ if matches!(method.function, Value::Function(_) | Value::Native(_))
                    && **name != *names.class =>
                {
                    return self.plain_attribute(&method.function, name);
                }
                _ => {}
            },
            Value::Native(native) => match name.as_str() {
                "__name__" | "__qualname__" => return Ok(Some(native.name.into())),
                "__module__" => return Ok(Some("builtins".into())),
                _ => {}
            },
            Value::Generator(generator) => {
                if let "__name__" | "__qualname__" = name.as_str() {
                    return Ok(Some(Value::Text(generator.name.clone())));
                }
            }
            Value::Range(range) => match name.as_str() {
                "start" => return Ok(Some(range.start.into())),
                "stop" => return Ok(Some(range.end.into())),
                "step" => return Ok(Some(range.step.into())),
                _ => {}
            },
            Value::Slice(parts) => match name.as_str() {
                "start" => return Ok(Some(parts[0].clone())),
                "stop" => return Ok(Some(parts[1].clone())),
                "step" => return Ok(Some(parts[2].clone())),
                _ => {}
            },
            Value::Wrapper(wrapper) => {
                let function = match &**wrapper {
                    Wrapper::Static(value) | Wrapper::ForClass(value) => {
                        if name.as_str() == "__func__" {
                            return Ok(Some(value.clone()));
                        }
                        value
                    }
                    Wrapper::Property {
                        get,
                        set,
                        delete,
                        documentation,
                    } => {
                        match name.as_str() {
                            "fget" => return Ok(Some(get.clone())),
                            "fset" => return Ok(Some(set.clone())),
                            "fdel" => return Ok(Some(delete.clone())),
                            "__doc__" if !documentation.is_none() => {
                                return Ok(Some(documentation.clone()));
                            }
                            _ => {}
                        }
                        get
                    }
                };
                // Such as `__isabstractmethod__`, or the name.
                if matches!(function, Value::Function(_))
                    && let Some(found) = self.plain_attribute(function, name)?
                    && **name != *names.class
                {
                    return Ok(Some(found));
                }
            }
            Value::Int(_) | Value::Big(_) | Value::Bool(_) => match name.as_str() {
                "real" | "numerator" => return Ok(Some(self.integer(object)?)),
                "imag" => return Ok(Some(Value::Int(0))),
                "denominator" => return Ok(Some(Value::Int(1))),
                _ => {}
            },
            Value::Float(_) => match name.as_str() {
                "real" => return Ok(Some(object.clone())),
                "imag" => return Ok(Some(Value::Float(0.0))),
                _ => {}
            },
            Value::File(file) => {
                if let Some(value) = file.attribute(name.as_str()) {
                    return Ok(Some(value));
                }
            }
            _ => {}
        }
        let class = self.class_of(object);
        if let Some(found) = class.find(name) {
            return self.bind(&found, object).map(Some);
        }
        if **name == *names.class {
            return Ok(Some(Value::Class(class)));
        }
        Ok(None)
    }

    pub(super) fn super_attribute(
        &self,
        parent: &Super,
        name: &Rc<Text>,
    ) -> Outcome<Option<Value>> {
        let names = &self.names;
        if **name == *names.class {
            return Ok(Some(Value::Class(self.types.super_class.clone())));
        }
        // Inside of a class method, the object is a class itself.
        let (class, is_class) = match &parent.object {
            Value::Class(class) if class.comes_from(&parent.class) => (class.clone(), true),
            object => (self.class_of(object), false),
        };
        let mut after = class
            .all()
            .skip_while(|one| !Rc::ptr_eq(one, &parent.class))
            .skip(1);
        let found = after.find_map(|class| class.fields.borrow().text(name).cloned());
        let Some(found) = found else {
            return Ok(match name.as_str() {
                "__init_subclass__" | "__set_name__" => Some(Value::native(
                    "__init_subclass__",
                    |_, _| Ok(Value::None),
                    Takes::Arguments,
                )),
                _ => None,
            });
        };
        if is_class {
            return self.bind_for_class(&found, &class).map(Some);
        }
        self.bind(&found, &parent.object).map(Some)
    }
}

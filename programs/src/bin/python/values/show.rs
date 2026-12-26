//! Turns values into text, like `repr` and `str`.

use super::floats;
use super::text::Text;
use super::value::{Class, Instance, Outcome, Takes, Value, ViewKind};
use crate::running::machine::Machine;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt::Write;

/// Text with quotes, as a program would write it.
pub fn quoted(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut result = String::with_capacity(text.len() + 2);
    result.push(quote);
    for letter in text.chars() {
        match letter {
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            _ if letter == quote => {
                result.push('\\');
                result.push(letter);
            }
            _ if is_visible(letter) => result.push(letter),
            _ => escape(letter, &mut result),
        }
    }
    result.push(quote);
    result
}

fn escape(letter: char, result: &mut String) {
    let code = letter as u32;
    let _ = match code {
        0..=0xFF => write!(result, "\\x{code:02x}"),
        0x100..=0xFFFF => write!(result, "\\u{code:04x}"),
        _ => write!(result, "\\U{code:08x}"),
    };
}

/// Whether a letter shows as itself.
pub fn is_visible(letter: char) -> bool {
    if letter.is_ascii() {
        return !letter.is_ascii_control();
    }
    let is_strange = matches!(
        letter as u32,
        0x80..=0xA0 | 0xAD | 0x1680 | 0x2000..=0x200F | 0x2028..=0x202F | 0x205F..=0x206F
            | 0x3000 | 0xE000..=0xF8FF | 0xFEFF | 0xFFF0..=0xFFFB | 0xFFFE..=0xFFFF
            | 0xE0000..=0x10FFFF
    );
    !is_strange
}

pub fn only_ascii(text: &str) -> String {
    let mut result = String::new();
    for letter in text.chars() {
        if letter.is_ascii() {
            result.push(letter);
        } else {
            escape(letter, &mut result);
        }
    }
    result
}

pub fn quoted_bytes(bytes: &[u8]) -> String {
    let quote = if bytes.contains(&b'\'') && !bytes.contains(&b'"') {
        '"'
    } else {
        '\''
    };
    let mut result = format!("b{quote}");
    for &byte in bytes {
        match byte {
            b'\\' => result.push_str("\\\\"),
            b'\n' => result.push_str("\\n"),
            b'\r' => result.push_str("\\r"),
            b'\t' => result.push_str("\\t"),
            _ if byte as char == quote => {
                result.push('\\');
                result.push(quote);
            }
            b' '..=b'~' => result.push(byte as char),
            _ => {
                let _ = write!(result, "\\x{byte:02x}");
            }
        }
    }
    result.push(quote);
    result
}

impl Machine {
    /// Like `str()`.
    pub fn string(&self, value: &Value) -> Outcome<String> {
        match value {
            Value::Text(text) => return Ok(text.as_str().into()),
            Value::Instance(instance) => {
                let class = instance.class.borrow().clone();
                if let Some(text) = self.own_text(value, &class, &self.names.str)? {
                    return Ok(text);
                }
                if class.comes_from(&self.types.base_exception) {
                    return self.error_message(instance);
                }
                if class.find_own(&self.names.repr).is_none()
                    && let Some(inner @ Value::Text(_)) = value.inner()
                {
                    return self.string(&inner);
                }
            }
            _ => {}
        }
        self.show(value)
    }

    /// Calls `__str__` or `__repr__`, if a class has its own.
    fn own_text(
        &self,
        value: &Value,
        class: &Rc<Class>,
        name: &Rc<Text>,
    ) -> Outcome<Option<String>> {
        let Some(function) = class.find_own(name) else {
            return Ok(None);
        };
        let function = self.bind(&function, value)?;
        let result = self.deeper(|| self.call_with(&function, Vec::new()))?;
        match result.as_text() {
            Some(text) => Ok(Some(text.as_str().into())),
            None => {
                let (name, kind) = (name.as_str(), self.type_name(&result));
                let message = format!("{name} returned non-string (type {kind})");
                Err(self.type_error(message))
            }
        }
    }

    pub fn error_message(&self, instance: &Rc<Instance>) -> Outcome<String> {
        let arguments = instance.field(&self.names.args).unwrap_or(Value::None);
        let Value::Tuple(arguments) = &arguments else {
            return Ok(String::new());
        };
        let class = instance.class.borrow().clone();
        if class.comes_from(&self.error_class("OSError")) && arguments.len() >= 2 {
            let (number, message) = (&arguments[0], &arguments[1]);
            let mut text = format!("[Errno {}] {}", self.string(number)?, self.string(message)?);
            if let Some(name) = arguments.get(2) {
                text.push_str(&format!(": {}", self.show(name)?));
            }
            return Ok(text);
        }
        if class.comes_from(&self.error_class("SyntaxError"))
            && let Some(line) = instance.field(&self.text("lineno"))
            && let Some(Value::Text(file)) = instance.field(&self.text("filename"))
            && let [message, ..] = &arguments[..]
        {
            let file = file.as_str().rsplit('/').next().unwrap_or("");
            return Ok(format!(
                "{} ({file}, line {})",
                self.string(message)?,
                self.string(&line)?
            ));
        }
        match &arguments[..] {
            [] => Ok(String::new()),
            [one] if class.comes_from(&self.error_class("KeyError")) => self.show(one),
            [one] => self.string(one),
            _ => self.show(&Value::Tuple(arguments.clone())),
        }
    }

    /// Like `repr()`.
    pub fn show(&self, value: &Value) -> Outcome<String> {
        Ok(match value {
            Value::Missing => "<missing>".into(),
            Value::None => "None".into(),
            Value::NotImplemented => "NotImplemented".into(),
            Value::Dots => "Ellipsis".into(),
            Value::Bool(true) => "True".into(),
            Value::Bool(false) => "False".into(),
            Value::Int(number) => number.to_string(),
            Value::Big(number) => number.text(10),
            Value::Float(number) => floats::show(*number),
            Value::Text(text) => quoted(text.as_str()),
            Value::Bytes(bytes) => quoted_bytes(bytes),
            Value::List(list) => {
                let items = list.0.borrow().clone();
                self.show_all(value, &items, "[", "]", "[...]")?
            }
            Value::Tuple(items) => {
                let end = if items.len() == 1 { ",)" } else { ")" };
                self.show_all(value, items, "(", end, "(...)")?
            }
            Value::Set(set) => {
                let items: Vec<Value> = {
                    let items = set.items.borrow();
                    items.iter().map(|(key, _)| key.clone()).collect()
                };
                let name = if set.is_frozen { "frozenset" } else { "set" };
                if items.is_empty() {
                    format!("{name}()")
                } else if set.is_frozen {
                    self.show_all(value, &items, "frozenset({", "})", "frozenset(...)")?
                } else {
                    self.show_all(value, &items, "{", "}", "set(...)")?
                }
            }
            Value::Dict(dict) => self.show_dict(value, dict)?,
            Value::Range(range) if range.step == 1 => {
                format!("range({}, {})", range.start, range.end)
            }
            Value::Range(range) => {
                format!("range({}, {}, {})", range.start, range.end, range.step)
            }
            Value::Slice(parts) => {
                let [start, end, step] = &**parts;
                let (start, end, step) = (self.show(start)?, self.show(end)?, self.show(step)?);
                format!("slice({start}, {end}, {step})")
            }
            Value::View(view) => {
                let name = self.type_name(value);
                if view.kind == ViewKind::Items {
                    let items = self.collect(value)?;
                    let start = format!("{name}([");
                    self.show_all(value, &items, &start, "])", "...")?
                } else {
                    format!("{name}({})", self.show(&Value::list(self.collect(value)?))?)
                }
            }
            Value::Iterator(iterator) => self.object_text(iterator.name, value),
            Value::Generator(generator) => self
                .object_text(
                    &format!("generator object {}", generator.name.as_str()),
                    value,
                )
                .replacen(" object at", " at", 1),
            Value::Function(function) => {
                let name = function.code.full_name.as_str();
                format!("<function {name} at {}>", address(value))
            }
            Value::Native(native) => match native.takes {
                Takes::Arguments => format!("<built-in function {}>", native.name),
                _ => format!("<method '{}'>", native.name),
            },
            Value::Method(method) => match &method.function {
                Value::Function(function) => {
                    let name = function.code.full_name.as_str();
                    let object = self.deeper(|| self.show(&method.object))?;
                    format!("<bound method {name} of {object}>")
                }
                Value::Native(native) => {
                    let class = self.type_name(&method.object);
                    let at = address(&method.object);
                    format!(
                        "<built-in method {} of {class} object at {at}>",
                        native.name
                    )
                }
                other => format!("<bound method {}>", self.show(other)?),
            },
            Value::Class(class) => {
                if let Some(meta) = &class.meta
                    && let Some(text) = self.own_text(value, meta, &self.names.repr)?
                {
                    return Ok(text);
                }
                self.class_text(class)
            }
            Value::Instance(instance) => {
                let class = instance.class.borrow().clone();
                if let Some(text) = self.own_text(value, &class, &self.names.repr)? {
                    return Ok(text);
                }
                return self.plain_show(value);
            }
            Value::Module(module) => {
                let name = module.name.as_str();
                match module.fields.borrow().text(&self.names.file) {
                    Some(Value::Text(file)) => {
                        format!("<module '{name}' from {}>", quoted(file.as_str()))
                    }
                    _ => format!("<module '{name}' (built-in)>"),
                }
            }
            Value::Super(parent) => {
                format!(
                    "<super: {}, {}>",
                    parent.class.name.as_str(),
                    self.show(&parent.object)?
                )
            }
            Value::File(file) => file.show(),
            Value::Wrapper(_) | Value::Opaque(_) => self.object_text(&self.type_name(value), value),
        })
    }

    /// Like `object.__repr__`, or that of the built-in value in an instance.
    pub fn plain_show(&self, value: &Value) -> Outcome<String> {
        let Value::Instance(instance) = value else {
            return self.show(value);
        };
        let class = instance.class.borrow().clone();
        if class.comes_from(&self.types.base_exception) {
            let arguments = instance.field(&self.names.args).unwrap_or(Value::None);
            let text = match &arguments {
                Value::Tuple(arguments) if arguments.len() == 1 => {
                    format!("({})", self.show(&arguments[0])?)
                }
                _ => self.show(&arguments)?,
            };
            return Ok(format!("{}{text}", class.name.as_str()));
        }
        if let Some(inner) = value.inner() {
            let text = self.show(&inner)?;
            // Sets say which class they are.
            return Ok(match &inner {
                Value::Set(set) if !set.is_frozen && !set.items.borrow().is_empty() => {
                    format!("{}({text})", class.name.as_str())
                }
                Value::Set(_) => {
                    let start = text.find('(').unwrap_or(0);
                    format!("{}{}", class.name.as_str(), &text[start..])
                }
                _ => text,
            });
        }
        let name = self.class_path(&class);
        Ok(format!("<{name} object at {}>", address(value)))
    }

    fn object_text(&self, name: &str, value: &Value) -> String {
        format!("<{name} object at {}>", address(value))
    }

    /// The name of a class with its module.
    fn class_path(&self, class: &Rc<Class>) -> String {
        let name = class.full_name.as_str();
        let module = class.fields.borrow().text(&self.names.module).cloned();
        match module {
            Some(Value::Text(module)) if !class.is_built_in && module.as_str() != "builtins" => {
                format!("{}.{name}", module.as_str())
            }
            _ => name.into(),
        }
    }

    pub fn class_text(&self, class: &Rc<Class>) -> String {
        format!("<class '{}'>", self.class_path(class))
    }

    /// Runs `action`, unless the value is being shown already.
    fn once(
        &self,
        value: &Value,
        action: impl FnOnce() -> Outcome<String>,
    ) -> Outcome<Option<String>> {
        let place = value.address().unwrap_or(0);
        if self.showing.borrow().contains(&place) {
            return Ok(None);
        }
        self.showing.borrow_mut().push(place);
        let result = self.deeper(action);
        self.showing.borrow_mut().pop();
        result.map(Some)
    }

    fn show_all(
        &self,
        value: &Value,
        items: &[Value],
        start: &str,
        end: &str,
        again: &str,
    ) -> Outcome<String> {
        let text = self.once(value, || {
            let mut text = String::from(start);
            for (place, item) in items.iter().enumerate() {
                if place > 0 {
                    text.push_str(", ");
                }
                text.push_str(&self.show(item)?);
            }
            text.push_str(end);
            Ok(text)
        })?;
        Ok(text.unwrap_or_else(|| again.into()))
    }

    fn show_dict(&self, value: &Value, dict: &super::dict::SharedDict) -> Outcome<String> {
        let text = self.once(value, || {
            let items: Vec<(Value, Value)> = {
                let dict = dict.borrow();
                dict.iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect()
            };
            let mut text = String::from("{");
            for (place, (key, value)) in items.iter().enumerate() {
                if place > 0 {
                    text.push_str(", ");
                }
                text.push_str(&self.show(key)?);
                text.push_str(": ");
                text.push_str(&self.show(value)?);
            }
            text.push('}');
            Ok(text)
        })?;
        Ok(text.unwrap_or_else(|| "{...}".into()))
    }
}

fn address(value: &Value) -> String {
    format!("{:#018x}", value.address().unwrap_or(0))
}

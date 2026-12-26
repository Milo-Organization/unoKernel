//! Goes through values that have others in them, and finds or changes those.

mod find;
mod items;
mod sort;
mod walk;

use super::value::{Outcome, Source, Value, ViewKind};
use crate::running::machine::Machine;
use alloc::format;
use alloc::vec::Vec;

impl Machine {
    /// Something that gives one value after the other.
    pub fn iterate(&self, value: &Value) -> Outcome {
        Ok(match value {
            Value::Iterator(_) | Value::Generator(_) | Value::File(_) => value.clone(),
            Value::List(list) => Value::iterator("list_iterator", Source::List(list.clone(), 0)),
            Value::Tuple(list) => Value::iterator("tuple_iterator", Source::Tuple(list.clone(), 0)),
            Value::Range(range) => Value::iterator(
                "range_iterator",
                Source::Range {
                    next: range.start,
                    step: range.step,
                    left: range.len(),
                },
            ),
            Value::Text(text) => {
                let text = text.clone();
                let mut at = 0;
                Value::steps("str_iterator", move |machine| {
                    let Some(letter) = text.as_str()[at..].chars().next() else {
                        return Ok(None);
                    };
                    at += letter.len_utf8();
                    let mut buffer = [0; 4];
                    Ok(Some(Value::Text(
                        machine.text(letter.encode_utf8(&mut buffer)),
                    )))
                })
            }
            Value::Bytes(bytes) => {
                let bytes = bytes.clone();
                let mut at = 0;
                Value::steps("bytes_iterator", move |_| {
                    at += 1;
                    Ok(bytes.get(at - 1).map(|&byte| Value::Int(byte.into())))
                })
            }
            Value::Dict(dict) => self.dict_iterator(dict.clone(), ViewKind::Keys),
            Value::View(view) => self.dict_iterator(view.dict.clone(), view.kind),
            Value::Set(set) => {
                let set = set.clone();
                let count = set.items.borrow().len();
                let mut at = 0;
                Value::steps("set_iterator", move |machine| {
                    let items = set.items.borrow();
                    if items.len() != count {
                        let message = "Set changed size during iteration";
                        return Err(machine.error("RuntimeError", message));
                    }
                    Ok(items.next(at).map(|(next, key, _)| {
                        at = next;
                        key.clone()
                    }))
                })
            }
            Value::Instance(_) | Value::Class(_) => {
                if let Some(iterator) = self.call_own(value, &self.names.iter, Vec::new())? {
                    let is_iterator = match &iterator {
                        Value::Instance(_) => {
                            self.own_method(&iterator, &self.names.next).is_some()
                        }
                        _ => matches!(
                            iterator,
                            Value::Iterator(_) | Value::Generator(_) | Value::File(_)
                        ),
                    };
                    if !is_iterator {
                        let name = self.type_name(&iterator);
                        let message = format!("iter() returned non-iterator of type '{name}'");
                        return Err(self.type_error(message));
                    }
                    return Ok(iterator);
                }
                if self.own_method(value, &self.names.get_item).is_some() {
                    let value = value.clone();
                    let mut at = 0;
                    return Ok(Value::steps("iterator", move |machine| {
                        at += 1;
                        match machine.item(&value, &Value::Int(at - 1)) {
                            Ok(value) => Ok(Some(value)),
                            Err(error)
                                if machine.is_error(&error, "IndexError")
                                    || machine.is_error(&error, "StopIteration") =>
                            {
                                Ok(None)
                            }
                            Err(error) => Err(error),
                        }
                    }));
                }
                match value.inner() {
                    Some(inner) => return self.iterate(&inner),
                    None => return Err(self.not_iterable(value)),
                }
            }
            _ => return Err(self.not_iterable(value)),
        })
    }
}

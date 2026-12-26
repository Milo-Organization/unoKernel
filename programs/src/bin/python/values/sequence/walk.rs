//! Goes through values, one after the other.

use crate::running::machine::Machine;
use crate::running::run::Step;
use crate::values::dict::SharedDict;
use crate::values::value::{Outcome, Source, Value, ViewKind};
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

impl Machine {
    pub(super) fn not_iterable(&self, value: &Value) -> Value {
        self.type_error(format!(
            "'{}' object is not iterable",
            self.type_name(value)
        ))
    }

    pub(super) fn dict_iterator(&self, dict: SharedDict, kind: ViewKind) -> Value {
        let count = dict.borrow().len();
        let mut at = 0;
        let name = match kind {
            ViewKind::Keys => "dict_keyiterator",
            ViewKind::Values => "dict_valueiterator",
            ViewKind::Items => "dict_itemiterator",
        };
        Value::steps(name, move |machine| {
            let items = dict.borrow();
            if items.len() != count {
                let message = "dictionary changed size during iteration";
                return Err(machine.error("RuntimeError", message));
            }
            Ok(items.next(at).map(|(next, key, value)| {
                at = next;
                match kind {
                    ViewKind::Keys => key.clone(),
                    ViewKind::Values => value.clone(),
                    ViewKind::Items => Value::tuple(vec![key.clone(), value.clone()]),
                }
            }))
        })
    }

    /// The next value, or nothing after the last one.
    pub fn next(&self, iterator: &Value) -> Outcome<Option<Value>> {
        match iterator {
            Value::Iterator(iterator) => {
                let Ok(mut source) = iterator.source.try_borrow_mut() else {
                    return Err(self.value_error("generator already executing"));
                };
                let next = match &mut *source {
                    Source::Range { next, step, left } => {
                        if *left == 0 {
                            return Ok(None);
                        }
                        *left -= 1;
                        let value = *next;
                        *next = next.wrapping_add(*step);
                        return Ok(Some(Value::Int(value)));
                    }
                    Source::List(list, at) => {
                        *at += 1;
                        list.0.borrow().get(*at - 1).cloned()
                    }
                    Source::Tuple(list, at) => {
                        *at += 1;
                        list.get(*at - 1).cloned()
                    }
                    Source::Steps(steps) => steps(self)?,
                    Source::Done => None,
                };
                if next.is_none() {
                    *source = Source::Done;
                }
                Ok(next)
            }
            Value::Generator(generator) => match self.resume(generator, Ok(Value::None))? {
                Step::Yielded(value) => Ok(Some(value)),
                Step::Returned(_) => Ok(None),
            },
            Value::File(file) => file.next_line(self),
            _ => match self.next_or_stop(iterator) {
                Ok(value) => Ok(Some(value)),
                Err(error) if self.is_error(&error, "StopIteration") => Ok(None),
                Err(error) => Err(error),
            },
        }
    }

    /// Like `next()`, which raises an exception after the last value.
    pub fn next_or_stop(&self, iterator: &Value) -> Outcome {
        match iterator {
            Value::Instance(_) => match self.call_own(iterator, &self.names.next, Vec::new())? {
                Some(value) => Ok(value),
                None => Err(self.not_iterator(iterator)),
            },
            Value::Generator(generator) => match self.resume(generator, Ok(Value::None))? {
                Step::Yielded(value) => Ok(value),
                Step::Returned(value) if value.is_none() => {
                    Err(self.error_with("StopIteration", Vec::new()))
                }
                Step::Returned(value) => Err(self.error_with("StopIteration", vec![value])),
            },
            Value::Iterator(_) | Value::File(_) => match self.next(iterator)? {
                Some(value) => Ok(value),
                None => Err(self.error_with("StopIteration", Vec::new())),
            },
            _ => Err(self.not_iterator(iterator)),
        }
    }

    pub(super) fn not_iterator(&self, value: &Value) -> Value {
        self.type_error(format!(
            "'{}' object is not an iterator",
            self.type_name(value)
        ))
    }

    /// Runs `action` with every value, until it says `false`.
    pub fn each(
        &self,
        value: &Value,
        mut action: impl FnMut(Value) -> Outcome<bool>,
    ) -> Outcome<()> {
        if let Value::Tuple(items) = value {
            for item in &**items {
                if !action(item.clone())? {
                    break;
                }
            }
            return Ok(());
        }
        let iterator = self.iterate(value)?;
        while let Some(value) = self.next(&iterator)? {
            if !action(value)? {
                break;
            }
        }
        Ok(())
    }

    pub fn collect(&self, value: &Value) -> Outcome<Vec<Value>> {
        match value {
            Value::List(list) => return Ok(list.0.borrow().clone()),
            Value::Tuple(list) => return Ok(list.to_vec()),
            _ => {}
        }
        let mut values = Vec::new();
        self.each(value, |value| {
            values.push(value);
            Ok(true)
        })?;
        Ok(values)
    }
}

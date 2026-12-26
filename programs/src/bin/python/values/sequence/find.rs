//! Finds things in others, and counts them.

use crate::running::machine::Machine;
use crate::values::dict::Dict;
use crate::values::value::{Outcome, Value, ViewKind};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

impl Machine {
    pub fn length(&self, value: &Value) -> Outcome<usize> {
        Ok(match value {
            Value::Text(text) => text.count(),
            Value::Bytes(bytes) => bytes.len(),
            Value::List(list) => list.0.borrow().len(),
            Value::Tuple(list) => list.len(),
            Value::Dict(dict) => dict.borrow().len(),
            Value::Set(set) => set.items.borrow().len(),
            Value::View(view) => view.dict.borrow().len(),
            Value::Range(range) => range.len() as usize,
            _ => {
                if let Some(length) = self.call_own(value, &self.names.len, Vec::new())? {
                    let length = self.index(&length)?;
                    if length < 0 {
                        return Err(self.value_error("__len__() should return >= 0"));
                    }
                    return Ok(length as usize);
                }
                match value.inner() {
                    Some(inner) => self.length(&inner)?,
                    None => {
                        let name = self.type_name(value);
                        let message = format!("object of type '{name}' has no len()");
                        return Err(self.type_error(message));
                    }
                }
            }
        })
    }

    pub fn contains(&self, all: &Value, value: &Value) -> Outcome<bool> {
        Ok(match all {
            Value::Text(text) => {
                let Some(part) = value.as_text() else {
                    let name = self.type_name(value);
                    return Err(self.type_error(format!(
                        "'in <string>' requires string as left operand, not {name}"
                    )));
                };
                text.as_str().contains(part.as_str())
            }
            Value::Bytes(bytes) => match value {
                Value::Bytes(part) => {
                    part.is_empty() || bytes.windows(part.len()).any(|one| one == &part[..])
                }
                _ => {
                    let byte = self.index(value)?;
                    bytes.iter().any(|&one| i64::from(one) == byte)
                }
            },
            Value::Dict(dict) => self.find_in(dict, value)?.is_some(),
            Value::Set(set) => self.find_in(&set.items, value)?.is_some(),
            Value::View(view) if view.kind == ViewKind::Keys => {
                self.find_in(&view.dict, value)?.is_some()
            }
            Value::Range(range) if matches!(value, Value::Int(_) | Value::Bool(_)) => {
                let distance = i128::from(self.index(value)?) - i128::from(range.start);
                let step = i128::from(range.step);
                distance % step == 0 && (0..i128::from(range.len())).contains(&(distance / step))
            }
            _ => {
                if let Some(answer) =
                    self.call_own(all, &self.names.contains, vec![value.clone()])?
                {
                    return self.truth(&answer);
                }
                let is_iterable = self.own_method(all, &self.names.iter).is_some();
                if let (Some(inner), false) = (all.inner(), is_iterable) {
                    return self.contains(&inner, value);
                }
                let iterator = self.iterate(all).map_err(|error| {
                    if self.is_error(&error, "TypeError") {
                        let name = self.type_name(all);
                        return self.type_error(format!(
                            "argument of type '{name}' is not a container or iterable"
                        ));
                    }
                    error
                })?;
                while let Some(one) = self.next(&iterator)? {
                    if self.same_or_equal(&one, value)? {
                        return Ok(true);
                    }
                }
                false
            }
        })
    }

    // Dictionaries.

    /// The place of a key.
    pub fn find_key(&self, dict: &RefCell<Dict>, hash: u64, key: &Value) -> Outcome<Option<usize>> {
        if let Ok(found) = dict.borrow().find(hash, key) {
            return Ok(found);
        }
        // Comparing them can need code of the program, which may use the dictionary.
        let mut step = 0;
        loop {
            let candidate = {
                let dict = dict.borrow();
                let found = dict.candidate(hash, &mut step);
                found.map(|(place, other)| (place, other.clone()))
            };
            let Some((place, other)) = candidate else {
                return Ok(None);
            };
            if self.same_or_equal(&other, key)? {
                return Ok(Some(place));
            }
        }
    }

    pub fn find_in(&self, dict: &RefCell<Dict>, key: &Value) -> Outcome<Option<usize>> {
        if let Value::Text(key) = key {
            let found = dict.borrow().find_text(key);
            if found.is_some() {
                return Ok(found);
            }
        }
        self.find_key(dict, self.hash_as(key, "a dict key")?, key)
    }

    pub fn look_up(&self, dict: &RefCell<Dict>, key: &Value) -> Outcome<Option<Value>> {
        let place = self.find_in(dict, key)?;
        Ok(place.and_then(|place| dict.borrow().value(place).cloned()))
    }

    /// Sets the value of a key.
    pub fn put(&self, dict: &RefCell<Dict>, key: Value, value: Value) -> Outcome<()> {
        let hash = self.hash_as(&key, "a dict key")?;
        match self.find_key(dict, hash, &key)? {
            Some(place) => {
                let old = dict.borrow_mut().set(place, value);
                drop(old);
            }
            None => dict.borrow_mut().insert(hash, key, value),
        }
        Ok(())
    }

    pub fn put_in_set(&self, set: &RefCell<Dict>, value: Value) -> Outcome<()> {
        let hash = self.hash_as(&value, "a set element")?;
        if self.find_key(set, hash, &value)?.is_none() {
            set.borrow_mut().insert(hash, value, Value::None);
        }
        Ok(())
    }

    pub fn take_out(&self, dict: &RefCell<Dict>, key: &Value) -> Outcome<Option<Value>> {
        let place = self.find_in(dict, key)?;
        let removed = place.and_then(|place| dict.borrow_mut().remove(place));
        Ok(removed.map(|(_, value)| value))
    }

    /// Puts everything from another dictionary in, or from a list of pairs.
    pub fn merge(&self, dict: &RefCell<Dict>, other: &Value) -> Outcome<()> {
        if let Value::Dict(other) = other.plain() {
            let items: Vec<(u64, Value, Value)> = {
                let other = other.borrow();
                let all = other.hashed();
                all.map(|(hash, key, value)| (hash, key.clone(), value.clone()))
                    .collect()
            };
            for (hash, key, value) in items {
                match self.find_key(dict, hash, &key)? {
                    Some(place) => {
                        let old = dict.borrow_mut().set(place, value);
                        drop(old);
                    }
                    None => dict.borrow_mut().insert(hash, key, value),
                }
            }
            return Ok(());
        }
        if let Some(keys) = self.find_or_none(other, &self.names.keys)? {
            let keys = self.call_with(&keys, Vec::new())?;
            return self.each(&keys, |key| {
                let value = self.item(other, &key)?;
                self.put(dict, key, value)?;
                Ok(true)
            });
        }
        let mut number = 0;
        self.each(other, |pair| {
            let is_iterable = !matches!(pair, Value::Int(_) | Value::Float(_) | Value::None);
            if !is_iterable {
                return Err(self.type_error("object is not iterable"));
            }
            let pair = self.collect(&pair)?;
            let count = pair.len();
            let Ok([key, value]) = <[Value; 2]>::try_from(pair) else {
                return Err(self.value_error(format!(
                    "dictionary update sequence element #{number} has length {count}; 2 is required"
                )));
            };
            number += 1;
            self.put(dict, key, value)?;
            Ok(true)
        })
    }

    /// The hash of something for a dictionary or a set. If it has none, the exception says
    /// what that was for.
    pub fn hash_as(&self, key: &Value, use_for: &str) -> Outcome<u64> {
        self.hash(key).map_err(|error| {
            let message = match &error {
                Value::Instance(error) => self.error_message(error).unwrap_or_default(),
                _ => String::new(),
            };
            if !message.starts_with("unhashable type") {
                return error;
            }
            let name = self.type_name(key);
            self.type_error(format!("cannot use '{name}' as {use_for} ({message})"))
        })
    }
}

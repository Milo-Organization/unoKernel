//! Goes through values that have others in them, and finds or changes those.

use super::dict::{Dict, SharedDict};
use super::machine::Machine;
use super::run::Step;
use super::value::*;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

/// Which items a slice takes.
pub struct Part {
    pub start: i64,
    pub step: i64,
    pub count: usize,
}

impl Part {
    fn places(&self) -> impl Iterator<Item = usize> + use<> {
        let (start, step) = (self.start, self.step);
        (0..self.count as i64).map(move |number| (start + number * step) as usize)
    }

    fn of<T: Clone>(&self, items: &[T]) -> Vec<T> {
        if self.step == 1 {
            let start = self.start as usize;
            return items[start.min(items.len())..][..self.count].to_vec();
        }
        self.places().map(|place| items[place].clone()).collect()
    }
}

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

    fn not_iterable(&self, value: &Value) -> Value {
        self.type_error(format!(
            "'{}' object is not iterable",
            self.type_name(value)
        ))
    }

    fn dict_iterator(&self, dict: SharedDict, kind: ViewKind) -> Value {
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

    fn not_iterator(&self, value: &Value) -> Value {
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

    // Items and slices.

    /// The place of an item, counted from the end if it is negative.
    fn place(&self, key: &Value, length: usize) -> Outcome<Option<usize>> {
        let place = self.index(key)?;
        let place = if place < 0 {
            place + length as i64
        } else {
            place
        };
        Ok((0..length as i64)
            .contains(&place)
            .then_some(place as usize))
    }

    /// Works out where a slice begins and ends.
    pub fn part(&self, slice: &[Value; 3], length: usize) -> Outcome<Part> {
        let length = length as i64;
        let number = |value: &Value| {
            if value.is_none() {
                return Ok(None);
            }
            match self.integer(value) {
                Ok(Value::Int(number)) => Ok(Some(number)),
                Ok(Value::Big(number)) => {
                    let end = i64::MAX / 4;
                    Ok(Some(if number.is_negative() { -end } else { end }))
                }
                _ => Err(self.type_error(
                    "slice indices must be integers or None or have an __index__ method",
                )),
            }
        };
        let step = number(&slice[2])?.unwrap_or(1);
        if step == 0 {
            return Err(self.value_error("slice step cannot be zero"));
        }
        // Going backwards, -1 is before the first one.
        let (low, high) = if step > 0 {
            (0, length)
        } else {
            (-1, length - 1)
        };
        let limit = |place: i64| {
            let place = if place < 0 { place + length } else { place };
            place.clamp(low, high)
        };
        let (first, last) = if step > 0 { (low, high) } else { (high, low) };
        let start = number(&slice[0])?.map_or(first, limit);
        let end = number(&slice[1])?.map_or(last, limit);
        let distance = if step > 0 { end - start } else { start - end };
        let size = step.unsigned_abs().min(i64::MAX as u64) as i64;
        let count = if distance <= 0 {
            0
        } else {
            (distance - 1) / size + 1
        };
        Ok(Part {
            start,
            step,
            count: count as usize,
        })
    }

    pub fn item(&self, object: &Value, key: &Value) -> Outcome {
        if let Value::Slice(slice) = key {
            match object {
                Value::List(list) => {
                    let list = list.0.borrow();
                    return Ok(Value::list(self.part(slice, list.len())?.of(&list)));
                }
                Value::Tuple(list) => {
                    return Ok(Value::tuple(self.part(slice, list.len())?.of(list)));
                }
                Value::Bytes(bytes) => {
                    return Ok(Value::bytes(self.part(slice, bytes.len())?.of(bytes)));
                }
                Value::Text(text) => {
                    let part = self.part(slice, text.count())?;
                    if part.step == 1 {
                        let start = part.start as usize;
                        return Ok(text.part(start, start + part.count).into());
                    }
                    let letters: Vec<char> = text.as_str().chars().collect();
                    let text: alloc::string::String = part.of(&letters).into_iter().collect();
                    return Ok(text.into());
                }
                Value::Range(range) => {
                    let part = self.part(slice, range.len() as usize)?;
                    let start = range.start + part.start * range.step;
                    let step = range.step * part.step;
                    return Ok(Value::Range(Rc::new(Range {
                        start,
                        end: start + step * part.count as i64,
                        step,
                    })));
                }
                _ => {}
            }
        }
        let is_number = |key: &Value| {
            matches!(
                key,
                Value::Int(_) | Value::Bool(_) | Value::Big(_) | Value::Instance(_)
            )
        };
        let wrong_key = |kind: &str| {
            let name = self.type_name(key);
            self.type_error(format!(
                "{kind} indices must be integers or slices, not {name}"
            ))
        };
        let outside = |message: &str| self.error("IndexError", message);
        match object {
            Value::List(list) => {
                if !is_number(key) {
                    return Err(wrong_key("list"));
                }
                let length = list.0.borrow().len();
                let place = self.place(key, length)?;
                let found = place.and_then(|place| list.0.borrow().get(place).cloned());
                found.ok_or_else(|| outside("list index out of range"))
            }
            Value::Tuple(list) => {
                if !is_number(key) {
                    return Err(wrong_key("tuple"));
                }
                match self.place(key, list.len())? {
                    Some(place) => Ok(list[place].clone()),
                    None => Err(outside("tuple index out of range")),
                }
            }
            Value::Text(text) => {
                if !is_number(key) {
                    let name = self.type_name(key);
                    let message = format!("string indices must be integers, not '{name}'");
                    return Err(self.type_error(message));
                }
                let place = self.place(key, text.count())?;
                match place.and_then(|place| text.character(place)) {
                    Some(letter) => {
                        let mut buffer = [0; 4];
                        Ok(Value::Text(self.text(letter.encode_utf8(&mut buffer))))
                    }
                    None => Err(outside("string index out of range")),
                }
            }
            Value::Bytes(bytes) => {
                if !is_number(key) {
                    return Err(wrong_key("byte"));
                }
                match self.place(key, bytes.len())? {
                    Some(place) => Ok(Value::Int(bytes[place].into())),
                    None => Err(outside("index out of range")),
                }
            }
            Value::Range(range) => {
                if !is_number(key) {
                    return Err(wrong_key("range"));
                }
                match self.place(key, range.len() as usize)? {
                    Some(place) => Ok(Value::Int(range.at(place as u64))),
                    None => Err(outside("range object index out of range")),
                }
            }
            Value::Dict(dict) => match self.look_up(dict, key)? {
                Some(value) => Ok(value),
                None => Err(self.error_with("KeyError", vec![key.clone()])),
            },
            Value::Instance(_) => {
                if let Some(value) =
                    self.call_own(object, &self.names.get_item, vec![key.clone()])?
                {
                    return Ok(value);
                }
                let Some(inner) = object.inner() else {
                    return Err(self.no_items(object));
                };
                if let Value::Dict(dict) = &inner {
                    if let Some(value) = self.look_up(dict, key)? {
                        return Ok(value);
                    }
                    let missing = &self.names.missing;
                    if let Some(value) = self.call_own(object, missing, vec![key.clone()])? {
                        return Ok(value);
                    }
                }
                self.item(&inner, key)
            }
            Value::Class(class) => {
                if let Some(value) =
                    self.call_own(object, &self.names.get_item, vec![key.clone()])?
                {
                    return Ok(value);
                }
                if let Some(function) = class.find_own(&self.names.class_item) {
                    let function = self.bind_for_class(&function, class)?;
                    return self.call_with(&function, vec![key.clone()]);
                }
                if class.is_built_in {
                    // Such as `list[int]`, which is only for people.
                    return Ok(object.clone());
                }
                let name = class.name.as_str();
                Err(self.type_error(format!("type '{name}' is not subscriptable")))
            }
            _ => Err(self.no_items(object)),
        }
    }

    fn no_items(&self, object: &Value) -> Value {
        let name = self.type_name(object);
        self.type_error(format!("'{name}' object is not subscriptable"))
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

    pub fn set_item(&self, object: &Value, key: Value, value: Value) -> Outcome<()> {
        match object {
            Value::List(list) => {
                if let Value::Slice(slice) = &key {
                    return self.set_slice(list, slice, &value);
                }
                let length = list.0.borrow().len();
                let place = self.place(&key, length).map_err(|error| {
                    if self.is_error(&error, "TypeError") {
                        let name = self.type_name(&key);
                        return self.type_error(format!(
                            "list indices must be integers or slices, not {name}"
                        ));
                    }
                    error
                })?;
                let Some(place) = place else {
                    let message = "list assignment index out of range";
                    return Err(self.error("IndexError", message));
                };
                let old = list
                    .0
                    .borrow_mut()
                    .get_mut(place)
                    .map(|old| core::mem::replace(old, value));
                drop(old);
                Ok(())
            }
            Value::Dict(dict) => self.put(dict, key, value),
            Value::Instance(_) => {
                let arguments = vec![key.clone(), value.clone()];
                if self
                    .call_own(object, &self.names.set_item, arguments)?
                    .is_some()
                {
                    return Ok(());
                }
                match object.inner() {
                    Some(inner) => self.set_item(&inner, key, value),
                    None => Err(self.no_item_change(object, "assignment")),
                }
            }
            Value::Class(_) => {
                let arguments = vec![key, value];
                match self.call_own(object, &self.names.set_item, arguments)? {
                    Some(_) => Ok(()),
                    None => Err(self.no_item_change(object, "assignment")),
                }
            }
            _ => Err(self.no_item_change(object, "assignment")),
        }
    }

    fn no_item_change(&self, object: &Value, what: &str) -> Value {
        let name = self.type_name(object);
        let verb = if what == "deletion" {
            "doesn't"
        } else {
            "does not"
        };
        self.type_error(format!("'{name}' object {verb} support item {what}"))
    }

    fn set_slice(&self, list: &Rc<List>, slice: &[Value; 3], value: &Value) -> Outcome<()> {
        let values = self.collect(value).map_err(|error| {
            if self.is_error(&error, "TypeError") {
                return self.type_error("must assign iterable to extended slice");
            }
            error
        })?;
        let length = list.0.borrow().len();
        let part = self.part(slice, length)?;
        let mut items = list.0.borrow_mut();
        if part.step == 1 {
            let start = (part.start as usize).min(items.len());
            let old: Vec<Value> = items.splice(start..start + part.count, values).collect();
            drop(items);
            drop(old);
            return Ok(());
        }
        if values.len() != part.count {
            return Err(self.value_error(format!(
                "attempt to assign sequence of size {} to extended slice of size {}",
                values.len(),
                part.count
            )));
        }
        for (place, value) in part.places().zip(values) {
            items[place] = value;
        }
        Ok(())
    }

    pub fn delete_item(&self, object: &Value, key: &Value) -> Outcome<()> {
        match object {
            Value::List(list) => {
                let length = list.0.borrow().len();
                if let Value::Slice(slice) = key {
                    let mut places: Vec<usize> = self.part(slice, length)?.places().collect();
                    places.sort_unstable();
                    let mut number = 0;
                    list.0.borrow_mut().retain(|_| {
                        number += 1;
                        places.binary_search(&(number - 1)).is_err()
                    });
                    return Ok(());
                }
                let Some(place) = self.place(key, length)? else {
                    let message = "list assignment index out of range";
                    return Err(self.error("IndexError", message));
                };
                let old = list.0.borrow_mut().remove(place);
                drop(old);
                Ok(())
            }
            Value::Dict(dict) => match self.take_out(dict, key)? {
                Some(_) => Ok(()),
                None => Err(self.error_with("KeyError", vec![key.clone()])),
            },
            _ => {
                let arguments = vec![key.clone()];
                if self
                    .call_own(object, &self.names.delete_item, arguments)?
                    .is_some()
                {
                    return Ok(());
                }
                match object.inner() {
                    Some(inner) => self.delete_item(&inner, key),
                    None => Err(self.no_item_change(object, "deletion")),
                }
            }
        }
    }

    /// Sorts values, by what `key` makes of them.
    pub fn sort(&self, values: Vec<Value>, key: &Value, is_reversed: bool) -> Outcome<Vec<Value>> {
        let mut pairs = Vec::with_capacity(values.len());
        for value in values {
            let key = if key.is_none() {
                Value::Missing
            } else {
                self.call_with(key, vec![value.clone()])?
            };
            pairs.push((key, value));
        }
        // Equal ones keep their order, also when it goes backwards.
        if is_reversed {
            pairs.reverse();
        }
        let mut failed = None;
        let has_key = !key.is_none();
        let mut is_less = |left: &(Value, Value), right: &(Value, Value)| {
            if failed.is_some() {
                return false;
            }
            let (left, right) = if has_key {
                (&left.0, &right.0)
            } else {
                (&left.1, &right.1)
            };
            self.is_less(left, right).unwrap_or_else(|error| {
                failed = Some(error);
                false
            })
        };
        merge_sort(&mut pairs, &mut is_less);
        if let Some(error) = failed {
            return Err(error);
        }
        if is_reversed {
            pairs.reverse();
        }
        Ok(pairs.into_iter().map(|(_, value)| value).collect())
    }
}

/// The one from the standard library wants an order that makes sense, but what a program
/// does need not. It only compares later ones with earlier ones, like Python.
fn merge_sort<T: Clone>(items: &mut Vec<T>, is_less: &mut impl FnMut(&T, &T) -> bool) {
    let count = items.len();
    // Short pieces first, by putting each item in its place.
    const SHORT: usize = 16;
    for start in (0..count).step_by(SHORT) {
        for place in start + 1..(start + SHORT).min(count) {
            let mut at = place;
            while at > start && is_less(&items[at], &items[at - 1]) {
                items.swap(at, at - 1);
                at -= 1;
            }
        }
    }
    let mut size = SHORT;
    while size < count {
        let mut result = Vec::with_capacity(count);
        for start in (0..count).step_by(size * 2) {
            let middle = (start + size).min(count);
            let end = (start + size * 2).min(count);
            let (mut left, mut right) = (start, middle);
            while left < middle && right < end {
                if is_less(&items[right], &items[left]) {
                    result.push(items[right].clone());
                    right += 1;
                } else {
                    result.push(items[left].clone());
                    left += 1;
                }
            }
            result.extend_from_slice(&items[left..middle]);
            result.extend_from_slice(&items[right..end]);
        }
        *items = result;
        size *= 2;
    }
}

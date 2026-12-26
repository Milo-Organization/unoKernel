//! Items and parts, as in `a[1]` and `a[2:5]`.

use crate::running::machine::Machine;
use crate::values::value::{List, Outcome, Range, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

/// Which items a slice takes.
pub struct Part {
    pub start: i64,
    pub step: i64,
    pub count: usize,
}

impl Part {
    pub(super) fn places(&self) -> impl Iterator<Item = usize> + use<> {
        let (start, step) = (self.start, self.step);
        (0..self.count as i64).map(move |number| (start + number * step) as usize)
    }

    pub(super) fn of<T: Clone>(&self, items: &[T]) -> Vec<T> {
        if self.step == 1 {
            let start = self.start as usize;
            return items[start.min(items.len())..][..self.count].to_vec();
        }
        self.places().map(|place| items[place].clone()).collect()
    }
}

impl Machine {
    // Items and slices.

    /// The place of an item, counted from the end if it is negative.
    pub(super) fn place(&self, key: &Value, length: usize) -> Outcome<Option<usize>> {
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

    pub(super) fn no_items(&self, object: &Value) -> Value {
        let name = self.type_name(object);
        self.type_error(format!("'{name}' object is not subscriptable"))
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

    pub(super) fn no_item_change(&self, object: &Value, what: &str) -> Value {
        let name = self.type_name(object);
        let verb = if what == "deletion" {
            "doesn't"
        } else {
            "does not"
        };
        self.type_error(format!("'{name}' object {verb} support item {what}"))
    }

    pub(super) fn set_slice(
        &self,
        list: &Rc<List>,
        slice: &[Value; 3],
        value: &Value,
    ) -> Outcome<()> {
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
}

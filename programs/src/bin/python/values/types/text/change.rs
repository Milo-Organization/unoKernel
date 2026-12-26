//! Makes other texts out of one.

use super::{is_space, text, text_of};
use crate::running::machine::Machine;
use crate::values::value::{Given, Outcome, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;

pub(super) fn swap_first(text: &str, is_title: bool) -> String {
    let mut result = String::with_capacity(text.len());
    let mut is_start = true;
    for letter in text.chars() {
        if is_start {
            result.extend(letter.to_uppercase());
        } else {
            result.extend(letter.to_lowercase());
        }
        is_start = is_title && !letter.is_alphabetic();
    }
    result
}

pub(super) fn strip(
    machine: &Machine,
    mut given: Given,
    name: &str,
    left: bool,
    right: bool,
) -> Outcome {
    let text = text(machine, &mut given)?;
    let [letters] = given.fixed(machine, name, ["chars"], 0)?;
    let letters = match &letters {
        Value::Missing | Value::None => None,
        letters => Some(text_of(machine, letters)?),
    };
    let fits = |letter: char| match &letters {
        Some(letters) => letters.as_str().contains(letter),
        None => is_space(letter),
    };
    let mut result = text.as_str();
    if left {
        result = result.trim_start_matches(fits);
    }
    if right {
        result = result.trim_end_matches(fits);
    }
    Ok(if result.len() == text.as_str().len() {
        Value::Text(text)
    } else {
        result.into()
    })
}

/// Makes text wider. The first number is how much of the room goes to the left.
pub(super) fn pad(
    machine: &Machine,
    mut given: Given,
    name: &str,
    left: fn(usize, usize) -> usize,
) -> Outcome {
    let text = text(machine, &mut given)?;
    let [width, fill] = given.fixed(machine, name, ["width", "fillchar"], 1)?;
    let width = machine.index(&width)?.max(0) as usize;
    let fill = if fill.is_missing() { " ".into() } else { fill };
    let fill = text_of(machine, &fill)?;
    if fill.count() != 1 {
        let message = "The fill character must be exactly one character long";
        return Err(machine.type_error(message));
    }
    if width <= text.count() {
        return Ok(Value::Text(text));
    }
    let room = width - text.count();
    let left = left(room, width);
    let (before, after) = (
        fill.as_str().repeat(left),
        fill.as_str().repeat(room - left),
    );
    Ok(format!("{before}{}{after}", text.as_str()).into())
}

pub(super) fn join(machine: &Machine, mut given: Given) -> Outcome {
    let separator = text(machine, &mut given)?;
    let [items] = given.fixed(machine, "str.join", ["iterable"], 1)?;
    let items = machine.collect(&items).map_err(|error| {
        if machine.is_error(&error, "TypeError") && matches!(items, Value::Int(_) | Value::None) {
            return machine.type_error("can only join an iterable");
        }
        error
    })?;
    let mut result = String::new();
    for (place, item) in items.iter().enumerate() {
        if place > 0 {
            result.push_str(separator.as_str());
        }
        let Some(item) = item.as_text() else {
            let name = machine.type_name(item);
            let message = format!("sequence item {place}: expected str instance, {name} found");
            return Err(machine.type_error(message));
        };
        result.push_str(item.as_str());
    }
    Ok(result.into())
}

pub(super) fn replace(machine: &Machine, mut given: Given) -> Outcome {
    let text = text(machine, &mut given)?;
    let [old, new, count] = given.fixed(machine, "replace", ["old", "new", "count"], 2)?;
    let (old, new) = (text_of(machine, &old)?, text_of(machine, &new)?);
    let count = if count.is_missing() {
        -1
    } else {
        machine.index(&count)?
    };
    let text = text.as_str();
    Ok(match usize::try_from(count) {
        Ok(count) => text.replacen(old.as_str(), new.as_str(), count).into(),
        Err(_) => text.replace(old.as_str(), new.as_str()).into(),
    })
}

pub(super) fn expand_tabs(text: &str, size: usize) -> String {
    let mut result = String::new();
    let mut column = 0;
    for letter in text.chars() {
        match letter {
            '\t' if size > 0 => {
                let count = size - column % size;
                result.extend(core::iter::repeat_n(' ', count));
                column += count;
            }
            '\t' => {}
            '\n' | '\r' => {
                result.push(letter);
                column = 0;
            }
            _ => {
                result.push(letter);
                column += 1;
            }
        }
    }
    result
}

pub(super) fn translate(machine: &Machine, mut given: Given) -> Outcome {
    let text = text(machine, &mut given)?;
    let [table] = given.fixed(machine, "str.translate", ["table"], 1)?;
    let mut result = String::new();
    for letter in text.as_str().chars() {
        let new = match machine.item(&table, &Value::Int(letter as i64)) {
            Ok(new) => new,
            Err(error) if machine.is_error(&error, "LookupError") => {
                result.push(letter);
                continue;
            }
            Err(error) => return Err(error),
        };
        match &new {
            Value::None => {}
            Value::Int(code) => {
                result.push(char::from_u32(*code as u32).unwrap_or('\u{FFFD}'));
            }
            _ => result.push_str(text_of(machine, &new)?.as_str()),
        }
    }
    Ok(result.into())
}

pub(super) fn make_table(machine: &Machine, given: Given) -> Outcome {
    let [from, to, without] = given.fixed(machine, "maketrans", ["x", "y", "z"], 1)?;
    let table = core::cell::RefCell::new(crate::values::dict::Dict::new());
    if to.is_missing() {
        let Value::Dict(from) = from.plain() else {
            let message = "if you give only one argument to maketrans it must be a dict";
            return Err(machine.type_error(message));
        };
        for (key, value) in from.borrow().iter() {
            let key = match key.as_text() {
                Some(text) => Value::Int(text.character(0).map_or(0, |letter| letter as i64)),
                None => key.clone(),
            };
            machine.put(&table, key, value.clone())?;
        }
    } else {
        let (from, to) = (text_of(machine, &from)?, text_of(machine, &to)?);
        if from.count() != to.count() {
            let message = "the first two maketrans arguments must have equal length";
            return Err(machine.value_error(message));
        }
        for (from, to) in from.as_str().chars().zip(to.as_str().chars()) {
            machine.put(&table, Value::Int(from as i64), Value::Int(to as i64))?;
        }
        if !without.is_missing() {
            for letter in text_of(machine, &without)?.as_str().chars() {
                machine.put(&table, Value::Int(letter as i64), Value::None)?;
            }
        }
    }
    Ok(Value::Dict(Rc::new(table)))
}

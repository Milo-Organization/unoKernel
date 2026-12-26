//! Takes values apart, as in `a, *b = c`.

use super::Frame;
use crate::running::machine::Machine;
use crate::values::value::{Outcome, Value};
use alloc::format;
use alloc::vec::Vec;

impl Machine {
    pub(super) fn unpack(&self, frame: &mut Frame, value: &Value, count: usize) -> Outcome<()> {
        match value {
            Value::Tuple(values) if values.len() == count => {
                frame.stack.extend(values.iter().rev().cloned());
                return Ok(());
            }
            Value::List(list) if list.0.borrow().len() == count => {
                frame.stack.extend(list.0.borrow().iter().rev().cloned());
                return Ok(());
            }
            _ => {}
        }
        let value_of = value;
        let iterator = self.iterate(value).map_err(|error| {
            if self.is_error(&error, "TypeError") {
                let name = self.type_name(value);
                return self.type_error(format!("cannot unpack non-iterable {name} object"));
            }
            error
        })?;
        let mut values = Vec::with_capacity(count);
        while let Some(value) = self.next(&iterator)? {
            if values.len() == count {
                // Python says how many there are if that is easy to know.
                let length = match value_of {
                    Value::List(_) | Value::Tuple(_) | Value::Dict(_) => {
                        Some(self.length(value_of)?)
                    }
                    _ => None,
                };
                let message = match length {
                    Some(got) => {
                        format!("too many values to unpack (expected {count}, got {got})")
                    }
                    None => format!("too many values to unpack (expected {count})"),
                };
                return Err(self.value_error(message));
            }
            values.push(value);
        }
        if values.len() < count {
            let got = values.len();
            let message = format!("not enough values to unpack (expected {count}, got {got})");
            return Err(self.value_error(message));
        }
        frame.stack.extend(values.into_iter().rev());
        Ok(())
    }

    pub(super) fn unpack_star(
        &self,
        frame: &mut Frame,
        value: &Value,
        before: usize,
        after: usize,
    ) -> Outcome<()> {
        let mut values = self.collect(value)?;
        if values.len() < before + after {
            return Err(self.value_error(format!(
                "not enough values to unpack (expected at least {}, got {})",
                before + after,
                values.len()
            )));
        }
        let last = values.split_off(values.len() - after);
        let middle = values.split_off(before);
        frame.stack.extend(last.into_iter().rev());
        frame.push(Value::list(middle));
        frame.stack.extend(values.into_iter().rev());
        Ok(())
    }

    /// The parts of an object that a pattern wants, or `None` if it does not fit.
    pub(super) fn parts_of(
        &self,
        object: &Value,
        class: &Value,
        positional: usize,
        names: &Value,
    ) -> Outcome {
        let Value::Class(wanted) = class else {
            return Err(self.type_error("called match pattern must be a class"));
        };
        if !self.is_instance(object, class)? {
            return Ok(Value::None);
        }
        let mut parts = Vec::new();
        if positional > 0 {
            let types = &self.types;
            let simple = [
                &types.int,
                &types.bool,
                &types.float,
                &types.text,
                &types.bytes,
                &types.list,
                &types.tuple,
                &types.dict,
                &types.set,
                &types.frozen_set,
            ];
            let fields = self.find_attribute(class, &self.names.match_args)?;
            if let Some(fields) = fields {
                let fields = self.collect(&fields)?;
                if fields.len() < positional {
                    let (name, count) = (wanted.name.as_str(), fields.len());
                    let plural = if count == 1 { "" } else { "s" };
                    return Err(self.type_error(format!(
                        "{name}() accepts {count} positional sub-pattern{plural} ({positional} given)"
                    )));
                }
                for field in &fields[..positional] {
                    let Value::Text(field) = field else {
                        return Err(self.type_error("__match_args__ elements must be strings"));
                    };
                    match self.find_or_none(object, field)? {
                        Some(value) => parts.push(value),
                        None => return Ok(Value::None),
                    }
                }
            } else if positional == 1 && simple.iter().any(|one| wanted.comes_from(one)) {
                parts.push(object.clone());
            } else {
                let name = wanted.name.as_str();
                return Err(self.type_error(format!(
                    "{name}() accepts 0 positional sub-patterns ({positional} given)"
                )));
            }
        }
        for name in self.collect(names)? {
            let Value::Text(name) = &name else {
                continue;
            };
            match self.find_or_none(object, name)? {
                Some(value) => parts.push(value),
                None => return Ok(Value::None),
            }
        }
        Ok(Value::tuple(parts))
    }
}

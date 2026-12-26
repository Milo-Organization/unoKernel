//! Whether a value is true, its hash, and whole numbers from it.

use super::Number;
use crate::running::machine::Machine;
use crate::values::big::Big;
use crate::values::floats;
use crate::values::text::mix;
use crate::values::value::{Outcome, Value};
use alloc::format;
use alloc::vec::Vec;

impl Machine {
    pub fn truth(&self, value: &Value) -> Outcome<bool> {
        Ok(match value {
            Value::Missing | Value::None => false,
            Value::Bool(value) => *value,
            Value::Int(value) => *value != 0,
            Value::Float(value) => *value != 0.0,
            Value::Text(text) => text.count() > 0,
            Value::Bytes(bytes) => !bytes.is_empty(),
            Value::List(list) => !list.0.borrow().is_empty(),
            Value::Tuple(list) => !list.is_empty(),
            Value::Dict(dict) => !dict.borrow().is_empty(),
            Value::Set(set) => !set.items.borrow().is_empty(),
            Value::Range(range) => range.len() > 0,
            Value::View(view) => !view.dict.borrow().is_empty(),
            Value::Instance(_) | Value::Class(_) => {
                if let Some(answer) = self.call_own(value, &self.names.bool, Vec::new())? {
                    return match answer {
                        Value::Bool(answer) => Ok(answer),
                        _ => {
                            let name = self.type_name(&answer);
                            let message = format!("__bool__ should return bool, returned {name}");
                            Err(self.type_error(message))
                        }
                    };
                }
                if self.own_method(value, &self.names.len).is_some() {
                    return Ok(self.length(value)? > 0);
                }
                match value.inner() {
                    Some(inner) => self.truth(&inner)?,
                    None => true,
                }
            }
            _ => true,
        })
    }

    pub fn hash(&self, value: &Value) -> Outcome<u64> {
        const PRIME: u64 = (1 << 61) - 1;
        let whole = |number: i64| {
            let rest = (number.unsigned_abs() % PRIME) as i64;
            (if number < 0 { -rest } else { rest }) as u64
        };
        Ok(match value {
            Value::Int(number) => whole(*number),
            Value::Bool(value) => u64::from(*value),
            Value::Big(number) => number.hash(),
            Value::Float(number) => {
                if number.is_nan() {
                    return Ok(0);
                }
                floats::hash(*number)
            }
            Value::Text(text) => text.hash(),
            Value::Bytes(bytes) => crate::values::text::hash_bytes(bytes),
            Value::Tuple(items) => {
                let mut hash = items.len() as u64;
                for item in &**items {
                    hash = mix(hash, self.deeper(|| self.hash(item))?);
                }
                hash
            }
            Value::Set(set) if set.is_frozen => {
                let items = set.items.borrow();
                let all = items.hashed().map(|(hash, _, _)| mix(3, hash));
                all.fold(5, u64::wrapping_add)
            }
            Value::Range(range) => mix(range.len(), range.start as u64),
            Value::Slice(_) | Value::List(_) | Value::Dict(_) | Value::Set(_) | Value::View(_) => {
                return Err(self.no_hash(value));
            }
            Value::None => 0xFCA8_6420,
            Value::Instance(instance) => {
                let class = instance.class.borrow().clone();
                match class.find_own(&self.names.hash) {
                    Some(Value::None) => return Err(self.no_hash(value)),
                    Some(function) => {
                        let function = self.bind(&function, value)?;
                        let result = self.deeper(|| self.call_with(&function, Vec::new()))?;
                        match result.number() {
                            Some(Number::Int(number)) => number as u64,
                            Some(Number::Big(number)) => number.hash(),
                            _ => {
                                let message = "__hash__ method should return an integer";
                                return Err(self.type_error(message));
                            }
                        }
                    }
                    None => match value.inner() {
                        Some(inner) => self.hash(&inner)?,
                        None => mix(7, value.address().unwrap_or(0) as u64) >> 4,
                    },
                }
            }
            Value::Method(method) => {
                let function = method.function.address().unwrap_or(0) as u64;
                mix(function, method.object.address().unwrap_or(0) as u64)
            }
            _ => mix(7, value.address().unwrap_or(0) as u64) >> 4,
        })
    }

    pub fn no_hash(&self, value: &Value) -> Value {
        self.type_error(format!("unhashable type: '{}'", self.type_name(value)))
    }

    /// A whole number, for things that want one.
    pub fn integer(&self, value: &Value) -> Outcome {
        match value {
            Value::Int(_) | Value::Big(_) => Ok(value.clone()),
            Value::Bool(value) => Ok(Value::Int(i64::from(*value))),
            _ => {
                if let Some(result) = self.call_own(value, &self.names.index, Vec::new())? {
                    return Ok(result);
                }
                match value.inner() {
                    Some(inner @ (Value::Int(_) | Value::Big(_) | Value::Bool(_))) => {
                        self.integer(&inner)
                    }
                    _ => {
                        let name = self.type_name(value);
                        let message =
                            format!("'{name}' object cannot be interpreted as an integer");
                        Err(self.type_error(message))
                    }
                }
            }
        }
    }

    pub fn index(&self, value: &Value) -> Outcome<i64> {
        match self.integer(value)? {
            Value::Int(value) => Ok(value),
            _ => Err(self.error(
                "OverflowError",
                "Python int too large to convert to C ssize_t",
            )),
        }
    }

    pub fn big(&self, value: &Value) -> Outcome<Big> {
        Ok(match self.integer(value)? {
            Value::Int(value) => value.into(),
            Value::Big(value) => (*value).clone(),
            _ => Big::default(),
        })
    }

    /// A number with a point, from any number.
    pub fn float(&self, value: &Value) -> Outcome<f64> {
        if let Some(number) = value.number() {
            return self.float_of(&number);
        }
        for name in [&self.names.float, &self.names.index] {
            if let Some(result) = self.call_own(value, name, Vec::new())?
                && let Some(number) = result.number()
            {
                return self.float_of(&number);
            }
        }
        let name = self.type_name(value);
        Err(self.type_error(format!("must be real number, not {name}")))
    }
}

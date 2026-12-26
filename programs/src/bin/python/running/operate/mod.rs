//! What operators do with values.

mod compare;
mod convert;
mod math;

use super::machine::Machine;
use crate::reading::tree::{Binary, Unary};
use crate::values::big::Big;
use crate::values::dict::Dict;
use crate::values::text::Text;
use crate::values::value::{Outcome, Value, ViewKind};
use alloc::format;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

#[derive(Clone)]
pub enum Number {
    Int(i64),
    Big(Rc<Big>),
    Float(f64),
}

impl Value {
    pub fn number(&self) -> Option<Number> {
        Some(match self {
            Self::Bool(value) => Number::Int(i64::from(*value)),
            Self::Int(value) => Number::Int(*value),
            Self::Big(value) => Number::Big(value.clone()),
            Self::Float(value) => Number::Float(*value),
            Self::Instance(_) => return self.inner()?.number(),
            _ => return None,
        })
    }

    /// The text, also of an instance that extends text.
    pub fn as_text(&self) -> Option<Rc<Text>> {
        match self {
            Self::Text(text) => Some(text.clone()),
            Self::Instance(_) => self.inner()?.as_text(),
            _ => None,
        }
    }
}

impl Number {
    fn big(&self) -> Option<Rc<Big>> {
        match self {
            Self::Int(value) => Some(Rc::new((*value).into())),
            Self::Big(value) => Some(value.clone()),
            Self::Float(_) => None,
        }
    }
}

/// How an operator looks, and the names of its methods.
fn names_of(operation: Binary) -> (&'static str, &'static str) {
    match operation {
        Binary::Add => ("+", "add"),
        Binary::Subtract => ("-", "sub"),
        Binary::Multiply => ("*", "mul"),
        Binary::Divide => ("/", "truediv"),
        Binary::FloorDivide => ("//", "floordiv"),
        Binary::Modulo => ("%", "mod"),
        Binary::Power => ("** or pow()", "pow"),
        Binary::MatrixMultiply => ("@", "matmul"),
        Binary::ShiftLeft => ("<<", "lshift"),
        Binary::ShiftRight => (">>", "rshift"),
        Binary::And => ("&", "and"),
        Binary::Or => ("|", "or"),
        Binary::Xor => ("^", "xor"),
    }
}

impl Machine {
    pub fn float_of(&self, number: &Number) -> Outcome<f64> {
        match number {
            Number::Int(value) => Ok(*value as f64),
            Number::Float(value) => Ok(*value),
            Number::Big(value) => value
                .float()
                .ok_or_else(|| self.error("OverflowError", "int too large to convert to float")),
        }
    }

    pub fn unary(&self, operation: Unary, value: &Value) -> Outcome {
        let (sign, name) = match operation {
            Unary::Not => return Ok(Value::Bool(!self.truth(value)?)),
            Unary::Minus => ("-", &self.names.neg),
            Unary::Plus => ("+", &self.names.pos),
            Unary::Invert => ("~", &self.names.invert),
        };
        if let Some(result) = self.call_own(value, name, Vec::new())? {
            return Ok(result);
        }
        match (operation, value.number()) {
            (Unary::Minus, Some(Number::Int(value))) => Ok(match value.checked_neg() {
                Some(value) => Value::Int(value),
                None => Big::from(value).negative().into(),
            }),
            (Unary::Minus, Some(Number::Big(value))) => Ok(value.negative().into()),
            (Unary::Minus, Some(Number::Float(value))) => Ok(Value::Float(-value)),
            (Unary::Plus, Some(Number::Int(value))) => Ok(Value::Int(value)),
            (Unary::Plus, Some(Number::Big(value))) => Ok(Value::Big(value)),
            (Unary::Plus, Some(Number::Float(value))) => Ok(Value::Float(value)),
            (Unary::Invert, Some(Number::Int(value))) => Ok(Value::Int(!value)),
            (Unary::Invert, Some(Number::Big(value))) => {
                Ok(value.negative().subtract(&1.into()).into())
            }
            _ => {
                let class = self.type_name(value);
                let message = format!("bad operand type for unary {sign}: '{class}'");
                Err(self.type_error(message))
            }
        }
    }

    pub fn binary(&self, operation: Binary, left: &Value, right: &Value) -> Outcome {
        self.binary_or_none(operation, left, right)?
            .ok_or_else(|| self.cannot(operation, left, right, ""))
    }

    fn cannot(&self, operation: Binary, left: &Value, right: &Value, more: &str) -> Value {
        let (a, b) = (self.type_name(left), self.type_name(right));
        let is_sequence = |value: &Value| {
            matches!(
                value,
                Value::Text(_) | Value::List(_) | Value::Tuple(_) | Value::Bytes(_)
            )
        };
        let message = match operation {
            Binary::Add if more.is_empty() && is_sequence(left) => match left {
                Value::Bytes(_) => format!("can't concat {b} to bytes"),
                _ => format!("can only concatenate {a} (not \"{b}\") to {a}"),
            },
            Binary::Multiply if is_sequence(left) => {
                format!("can't multiply sequence by non-int of type '{b}'")
            }
            Binary::Multiply if is_sequence(right) => {
                format!("can't multiply sequence by non-int of type '{a}'")
            }
            _ => {
                let sign = names_of(operation).0;
                let sign = if more.is_empty() {
                    sign
                } else {
                    sign.split(' ').next().unwrap_or("")
                };
                format!("unsupported operand type(s) for {sign}{more}: '{a}' and '{b}'")
            }
        };
        self.type_error(message)
    }

    fn binary_or_none(
        &self,
        operation: Binary,
        left: &Value,
        right: &Value,
    ) -> Outcome<Option<Value>> {
        let has_own = |value: &Value| match value {
            Value::Instance(_) => true,
            Value::Class(class) => class.meta.is_some(),
            _ => false,
        };
        if !has_own(left) && !has_own(right) {
            return self.plain_binary(operation, left, right);
        }
        let name = names_of(operation).1;
        let (own, other) = (format!("__{name}__"), format!("__r{name}__"));
        let (own, other) = (self.text(&own), self.text(&other));
        let try_one =
            |object: &Value, name: &Rc<Text>, argument: &Value| -> Outcome<Option<Value>> {
                let result = self.call_own(object, name, vec![argument.clone()])?;
                Ok(result.filter(|result| !matches!(result, Value::NotImplemented)))
            };
        // The more special one of two classes gets asked first.
        let (class, other_class) = (self.class_of(left), self.class_of(right));
        let is_special = !Rc::ptr_eq(&class, &other_class)
            && other_class.comes_from(&class)
            && other_class.find_own(&other).is_some();
        if is_special && let Some(result) = try_one(right, &other, left)? {
            return Ok(Some(result));
        }
        if let Some(result) = try_one(left, &own, right)? {
            return Ok(Some(result));
        }
        if !is_special
            && !Rc::ptr_eq(&class, &other_class)
            && let Some(result) = try_one(right, &other, left)?
        {
            return Ok(Some(result));
        }
        self.plain_binary(operation, &left.plain(), &right.plain())
    }

    /// Only for the values that are built in.
    pub fn plain_binary(
        &self,
        operation: Binary,
        left: &Value,
        right: &Value,
    ) -> Outcome<Option<Value>> {
        if let (Value::Bool(left), Value::Bool(right)) = (left, right) {
            match operation {
                Binary::And => return Ok(Some(Value::Bool(left & right))),
                Binary::Or => return Ok(Some(Value::Bool(left | right))),
                Binary::Xor => return Ok(Some(Value::Bool(left ^ right))),
                _ => {}
            }
        }
        if let (Some(left), Some(right)) = (left.number(), right.number()) {
            return self.calculate(operation, left, right);
        }
        Ok(Some(match (operation, left, right) {
            (Binary::Add, Value::Text(left), Value::Text(right)) => {
                let mut text = alloc::string::String::with_capacity(
                    left.as_str().len() + right.as_str().len(),
                );
                text.push_str(left.as_str());
                text.push_str(right.as_str());
                text.into()
            }
            (Binary::Add, Value::List(left), Value::List(right)) => {
                let mut items = left.0.borrow().clone();
                items.extend(right.0.borrow().iter().cloned());
                Value::list(items)
            }
            (Binary::Add, Value::Tuple(left), Value::Tuple(right)) => {
                Value::tuple(left.iter().chain(right.iter()).cloned().collect())
            }
            (Binary::Add, Value::Bytes(left), Value::Bytes(right)) => {
                Value::bytes(left.iter().chain(right.iter()).copied().collect())
            }
            (Binary::Multiply, sequence, count) | (Binary::Multiply, count, sequence)
                if matches!(count, Value::Int(_) | Value::Bool(_) | Value::Big(_))
                    && !matches!(sequence, Value::Int(_)) =>
            {
                let count = self.index(count)?.max(0) as usize;
                return self.repeat(sequence, count);
            }
            (Binary::Modulo, Value::Text(format), _) => {
                self.old_format(format.as_str(), right)?.into()
            }
            (Binary::Modulo, Value::Bytes(format), _) => self.old_format_bytes(format, right)?,
            (Binary::Or, Value::Dict(left), Value::Dict(right)) => {
                let result = left.borrow().copied().shared();
                self.merge(&result, &Value::Dict(right.clone()))?;
                Value::Dict(result)
            }
            // Types with `|` between them are for `isinstance`.
            (
                Binary::Or,
                Value::Class(_) | Value::None | Value::Tuple(_),
                Value::Class(_) | Value::None | Value::Tuple(_),
            ) => {
                let mut all = Vec::new();
                for part in [left, right] {
                    match part {
                        Value::Tuple(parts) => all.extend(parts.iter().cloned()),
                        _ => all.push(part.clone()),
                    }
                }
                Value::tuple(all)
            }
            (Binary::Or | Binary::And | Binary::Subtract | Binary::Xor, _, _) => {
                let (Some(a), Some(b)) = (self.as_set(left)?, self.as_set(right)?) else {
                    return Ok(None);
                };
                let is_frozen = matches!(left, Value::Set(set) if set.is_frozen);
                Value::set(self.combine(operation, &a, &b)?, is_frozen)
            }
            _ => return Ok(None),
        }))
    }

    /// The items of a set, or of something that works like one.
    pub fn as_set(&self, value: &Value) -> Outcome<Option<RefCell<Dict>>> {
        Ok(match value {
            Value::Set(set) => Some(RefCell::new(set.items.borrow().copied())),
            Value::View(view) if view.kind != ViewKind::Values => Some(self.to_set(value)?),
            _ => None,
        })
    }

    pub fn to_set(&self, value: &Value) -> Outcome<RefCell<Dict>> {
        let set = RefCell::new(Dict::new());
        self.each(value, |value| {
            self.put_in_set(&set, value)?;
            Ok(true)
        })?;
        Ok(set)
    }

    pub fn combine(
        &self,
        operation: Binary,
        left: &RefCell<Dict>,
        right: &RefCell<Dict>,
    ) -> Outcome<Dict> {
        let result = RefCell::new(Dict::new());
        let keys = |set: &RefCell<Dict>| -> Vec<(u64, Value)> {
            let set = set.borrow();
            set.hashed()
                .map(|(hash, key, _)| (hash, key.clone()))
                .collect()
        };
        for (hash, key) in keys(left) {
            let is_in_both = match operation {
                Binary::Or => false,
                _ => self.find_key(right, hash, &key)?.is_some(),
            };
            if is_in_both == (operation == Binary::And) {
                result.borrow_mut().insert(hash, key, Value::None);
            }
        }
        if matches!(operation, Binary::Or | Binary::Xor) {
            for (hash, key) in keys(right) {
                if self.find_key(left, hash, &key)?.is_none() {
                    result.borrow_mut().insert(hash, key, Value::None);
                }
            }
        }
        Ok(result.into_inner())
    }

    fn repeat(&self, sequence: &Value, count: usize) -> Outcome<Option<Value>> {
        let length = match sequence {
            Value::Text(text) => text.as_str().len(),
            Value::Bytes(bytes) => bytes.len(),
            Value::List(list) => list.0.borrow().len() * 32,
            Value::Tuple(list) => list.len() * 32,
            _ => return Ok(None),
        };
        if length.checked_mul(count).is_none_or(|size| size > 1 << 34) {
            return Err(self.error_with("MemoryError", Vec::new()));
        }
        Ok(Some(match sequence {
            Value::Text(text) => text.as_str().repeat(count).into(),
            Value::Bytes(bytes) => Value::bytes(bytes.repeat(count)),
            Value::List(list) => {
                let list = list.0.borrow();
                let mut items = Vec::with_capacity(list.len() * count);
                (0..count).for_each(|_| items.extend(list.iter().cloned()));
                Value::list(items)
            }
            Value::Tuple(list) => {
                let mut items = Vec::with_capacity(list.len() * count);
                (0..count).for_each(|_| items.extend(list.iter().cloned()));
                Value::tuple(items)
            }
            _ => return Ok(None),
        }))
    }

    /// What `+=` and others do.
    pub fn change(&self, operation: Binary, left: Value, right: &Value) -> Outcome {
        match (operation, &left) {
            (Binary::Add, Value::List(list)) => {
                let items = self.collect(right)?;
                list.0.borrow_mut().extend(items);
                return Ok(left);
            }
            (Binary::Multiply, Value::List(list)) => {
                if let Value::List(result) = self.binary(operation, &left, right)? {
                    let items = result.0.take();
                    let old = core::mem::replace(&mut *list.0.borrow_mut(), items);
                    drop(old);
                    return Ok(left);
                }
            }
            (Binary::Or, Value::Dict(dict)) => {
                self.merge(dict, right)?;
                return Ok(left);
            }
            (Binary::Or | Binary::And | Binary::Subtract | Binary::Xor, Value::Set(set))
                if !set.is_frozen =>
            {
                if let Some(other) = self.as_set(right)? {
                    let result = self.combine(operation, &set.items, &other)?;
                    *set.items.borrow_mut() = result;
                    return Ok(left);
                }
            }
            (_, Value::Instance(_)) => {
                let name = self.text(&format!("__i{}__", names_of(operation).1));
                let result = self.call_own(&left, &name, vec![right.clone()])?;
                if let Some(result) = result
                    && !matches!(result, Value::NotImplemented)
                {
                    return Ok(result);
                }
            }
            _ => {}
        }
        self.binary_or_none(operation, &left, right)?
            .ok_or_else(|| {
                let more = match &left {
                    Value::Text(_) | Value::Tuple(_) | Value::Bytes(_) => "",
                    _ => "=",
                };
                self.cannot(operation, &left, right, more)
            })
    }
}

//! What operators do with values.

use super::big::Big;
use super::dict::Dict;
use super::floats;
use super::machine::Machine;
use super::text::{Text, mix};
use super::tree::{Binary, Compare, Unary};
use super::value::*;
use alloc::format;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::cmp::Ordering;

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

    fn no_zero(&self) -> Value {
        self.error("ZeroDivisionError", "division by zero")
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

    fn calculate(&self, operation: Binary, left: Number, right: Number) -> Outcome<Option<Value>> {
        if let (Some(a), Some(b)) = (left.big(), right.big()) {
            return self.whole(operation, &left, &right, &a, &b).map(Some);
        }
        let (a, b) = (self.float_of(&left)?, self.float_of(&right)?);
        let result = match operation {
            Binary::Add => a + b,
            Binary::Subtract => a - b,
            Binary::Multiply => a * b,
            Binary::Divide | Binary::FloorDivide | Binary::Modulo if b == 0.0 => {
                return Err(self.no_zero());
            }
            Binary::Divide => a / b,
            Binary::FloorDivide => floats::divide(a, b).0,
            Binary::Modulo => floats::divide(a, b).1,
            Binary::Power => return self.float_power(a, b).map(Some),
            _ => return Ok(None),
        };
        Ok(Some(Value::Float(result)))
    }

    fn float_power(&self, a: f64, b: f64) -> Outcome {
        if a == 0.0 && b < 0.0 {
            return Err(self.error("ZeroDivisionError", "zero to a negative power"));
        }
        if a < 0.0 && b.is_finite() && a.is_finite() && floats::floor(b) != b {
            let globals = self.globals.borrow().clone();
            let module = self.import(&self.text("_complex"), &globals, true)?;
            let class = self.attribute(&module, &self.text("complex"))?;
            let number = self.call_with(&class, vec![Value::Float(a)])?;
            return self.binary(Binary::Power, &number, &Value::Float(b));
        }
        let result = floats::pow(a, b);
        if result.is_infinite() && a.is_finite() && b.is_finite() {
            let arguments = vec![Value::Int(34), "Result too large".into()];
            return Err(self.error_with("OverflowError", arguments));
        }
        Ok(Value::Float(result))
    }

    /// Whole numbers.
    fn whole(&self, operation: Binary, left: &Number, right: &Number, a: &Big, b: &Big) -> Outcome {
        let is_division = matches!(
            operation,
            Binary::Divide | Binary::FloorDivide | Binary::Modulo
        );
        if is_division && b.is_zero() {
            return Err(self.no_zero());
        }
        Ok(match operation {
            Binary::Add => a.add(b).into(),
            Binary::Subtract => a.subtract(b).into(),
            Binary::Multiply => a.multiply(b).into(),
            Binary::Divide => Value::Float(self.true_divide(a, b)?),
            Binary::FloorDivide => a.divide(b).0.into(),
            Binary::Modulo => a.divide(b).1.into(),
            Binary::Power => {
                if b.is_negative() {
                    return self.float_power(self.float_of(left)?, self.float_of(right)?);
                }
                let power = b.small().unwrap_or(i64::MAX) as u64;
                let is_huge = (a.bits() as u64).saturating_mul(power) > 1 << 32;
                if is_huge && a.bits() > 1 {
                    return Err(self.error_with("MemoryError", Vec::new()));
                }
                if a.bits() <= 1 {
                    let is_minus = a.is_negative() && b.is_odd();
                    let result = i64::from(!a.is_zero() || power == 0);
                    return Ok(Value::Int(if is_minus { -result } else { result }));
                }
                a.power(power).into()
            }
            Binary::ShiftLeft | Binary::ShiftRight => {
                if b.is_negative() {
                    return Err(self.value_error("negative shift count"));
                }
                let bits = b.small().unwrap_or(i64::MAX) as usize;
                if operation == Binary::ShiftRight {
                    let all = a.bits();
                    a.shift_right(bits.min(all + 1)).into()
                } else if a.is_zero() {
                    Value::Int(0)
                } else if bits > 1 << 33 {
                    return Err(self.error("OverflowError", "too many digits in integer"));
                } else {
                    a.shift_left(bits).into()
                }
            }
            Binary::And => a.bitwise(b, |a, b| a & b).into(),
            Binary::Or => a.bitwise(b, |a, b| a | b).into(),
            Binary::Xor => a.bitwise(b, |a, b| a ^ b).into(),
            Binary::MatrixMultiply => {
                return Err(self.type_error("unsupported operand type(s) for @: 'int' and 'int'"));
            }
        })
    }

    /// The float that is nearest to a fraction.
    pub fn true_divide(&self, a: &Big, b: &Big) -> Outcome<f64> {
        if a.bits() <= 53
            && b.bits() <= 53
            && let (Some(a), Some(b)) = (a.float(), b.float())
        {
            return Ok(a / b);
        }
        // Two more bits than a float has, and one that says if something is left.
        let shift = 66 + b.bits() as i64 - a.bits() as i64;
        let (top, bottom) = (a.absolute(), b.absolute());
        let (top, bottom) = if shift >= 0 {
            (top.shift_left(shift as usize), bottom)
        } else {
            (top, bottom.shift_left(-shift as usize))
        };
        let (mut result, rest) = top.divide(&bottom);
        if !rest.is_zero() {
            result = result.bitwise(&1.into(), |a, b| a | b);
        }
        let power = -shift as i32;
        let mut number = result.float().unwrap_or(0.0);
        if power < -1070 {
            // Rounding twice would be wrong for the smallest numbers.
            number = floats::join(number, -100);
            number = floats::join(number, power + 100);
        } else {
            number = floats::join(number, power);
        }
        if number.is_infinite() {
            let message = "integer division result too large for a float";
            return Err(self.error("OverflowError", message));
        }
        let is_negative = a.is_negative() != b.is_negative();
        Ok(if is_negative { -number } else { number })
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

    pub fn compare(&self, how: Compare, left: &Value, right: &Value) -> Outcome {
        Ok(Value::Bool(match how {
            Compare::Is => left.is(right),
            Compare::IsNot => !left.is(right),
            Compare::In => self.contains(right, left)?,
            Compare::NotIn => !self.contains(right, left)?,
            Compare::Equal => return self.equal_value(left, right),
            Compare::NotEqual => {
                let arguments = vec![right.clone()];
                if let Some(result) = self.call_own(left, &self.names.ne, arguments)?
                    && !matches!(result, Value::NotImplemented)
                {
                    return Ok(result);
                }
                let result = self.equal_value(left, right)?;
                !self.truth(&result)?
            }
            _ => return self.order(how, left, right),
        }))
    }

    pub fn equal(&self, left: &Value, right: &Value) -> Outcome<bool> {
        match left.is_same(right) {
            // Not a number is not even equal to itself, but in a list it is.
            Some(answer) if !matches!(left, Value::Float(_)) => Ok(answer),
            _ => {
                let result = self.equal_value(left, right)?;
                self.truth(&result)
            }
        }
    }

    /// Whether two things in a list or dictionary are equal.
    pub fn same_or_equal(&self, left: &Value, right: &Value) -> Outcome<bool> {
        Ok(left.is(right) || self.equal(left, right)?)
    }

    fn equal_value(&self, left: &Value, right: &Value) -> Outcome {
        let has_own = |value: &Value| self.own_method(value, &self.names.eq).is_some();
        let (left_own, right_own) = (has_own(left), has_own(right));
        if left_own || right_own {
            let is_first = right_own
                && !Rc::ptr_eq(&self.class_of(left), &self.class_of(right))
                && self.class_of(right).comes_from(&self.class_of(left));
            let pairs = [(left, right, left_own), (right, left, right_own)];
            let order = if is_first { [1, 0] } else { [0, 1] };
            for place in order {
                let (one, other, own) = pairs[place];
                if own {
                    let result = self.call_own(one, &self.names.eq, vec![other.clone()])?;
                    if let Some(result) = result
                        && !matches!(result, Value::NotImplemented)
                    {
                        return Ok(result);
                    }
                }
            }
            if left.inner().is_none() || right.inner().is_none() {
                return Ok(Value::Bool(left.is(right)));
            }
        }
        Ok(Value::Bool(
            self.plain_equal(&left.plain(), &right.plain())?,
        ))
    }

    fn plain_equal(&self, left: &Value, right: &Value) -> Outcome<bool> {
        if let (Some(left), Some(right)) = (left.number(), right.number()) {
            return Ok(order_numbers(&left, &right) == Some(Ordering::Equal));
        }
        Ok(match (left, right) {
            (Value::Text(left), Value::Text(right)) => left == right,
            (Value::Bytes(left), Value::Bytes(right)) => left == right,
            (Value::List(left), Value::List(right)) => {
                if Rc::ptr_eq(left, right) {
                    return Ok(true);
                }
                let (left, right) = (left.0.borrow().clone(), right.0.borrow().clone());
                self.all_equal(&left, &right)?
            }
            (Value::Tuple(left), Value::Tuple(right)) => self.all_equal(left, right)?,
            (Value::Dict(left), Value::Dict(right)) => {
                if Rc::ptr_eq(left, right) {
                    return Ok(true);
                }
                if left.borrow().len() != right.borrow().len() {
                    return Ok(false);
                }
                let items: Vec<(u64, Value, Value)> = {
                    let left = left.borrow();
                    let all = left.hashed();
                    all.map(|(hash, key, value)| (hash, key.clone(), value.clone()))
                        .collect()
                };
                for (hash, key, value) in items {
                    let Some(place) = self.find_key(right, hash, &key)? else {
                        return Ok(false);
                    };
                    let other = right.borrow().value(place).cloned();
                    let other = other.unwrap_or(Value::Missing);
                    if !self.deeper(|| self.same_or_equal(&value, &other))? {
                        return Ok(false);
                    }
                }
                true
            }
            (Value::Set(_) | Value::View(_), Value::Set(_) | Value::View(_)) => {
                match (self.as_set(left)?, self.as_set(right)?) {
                    (Some(left), Some(right)) => {
                        let is_as_long = left.borrow().len() == right.borrow().len();
                        is_as_long && self.is_part(&left, &right)?
                    }
                    _ => left.is(right),
                }
            }
            (Value::Range(left), Value::Range(right)) => {
                let count = left.len();
                count == right.len()
                    && (count == 0
                        || (left.start == right.start && (count == 1 || left.step == right.step)))
            }
            (Value::Slice(left), Value::Slice(right)) => self.all_equal(&left[..], &right[..])?,
            (Value::Method(left), Value::Method(right)) => {
                left.object.is(&right.object) && left.function.is(&right.function)
            }
            _ => left.is(right),
        })
    }

    fn all_equal(&self, left: &[Value], right: &[Value]) -> Outcome<bool> {
        if left.len() != right.len() {
            return Ok(false);
        }
        for (left, right) in left.iter().zip(right) {
            let is_equal = match left.is_same(right) {
                Some(answer) => answer,
                None => self.deeper(|| self.equal(left, right))?,
            };
            if !is_equal {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether everything in a set is in another one.
    pub fn is_part(&self, part: &RefCell<Dict>, whole: &RefCell<Dict>) -> Outcome<bool> {
        let part = part.borrow().copied();
        for (hash, key, _) in part.hashed() {
            if self.find_key(whole, hash, key)?.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `<` and the others.
    fn order(&self, how: Compare, left: &Value, right: &Value) -> Outcome {
        let names = &self.names;
        let (name, other, sign) = match how {
            Compare::Less => (&names.lt, &names.gt, "<"),
            Compare::LessEqual => (&names.le, &names.ge, "<="),
            Compare::Greater => (&names.gt, &names.lt, ">"),
            _ => (&names.ge, &names.le, ">="),
        };
        if let Some(result) = self.call_own(left, name, vec![right.clone()])?
            && !matches!(result, Value::NotImplemented)
        {
            return Ok(result);
        }
        if let Some(result) = self.call_own(right, other, vec![left.clone()])?
            && !matches!(result, Value::NotImplemented)
        {
            return Ok(result);
        }
        let fits = |order: Ordering| match how {
            Compare::Less => order.is_lt(),
            Compare::LessEqual => order.is_le(),
            Compare::Greater => order.is_gt(),
            _ => order.is_ge(),
        };
        let (a, b) = (left.plain(), right.plain());
        if let (Some(a), Some(b)) = (a.number(), b.number()) {
            return Ok(Value::Bool(order_numbers(&a, &b).is_some_and(fits)));
        }
        let (a, b) = match (&a, &b) {
            (Value::Text(a), Value::Text(b)) => {
                return Ok(Value::Bool(fits(a.as_str().cmp(b.as_str()))));
            }
            (Value::Bytes(a), Value::Bytes(b)) => return Ok(Value::Bool(fits(a.cmp(b)))),
            (Value::List(a), Value::List(b)) => (a.0.borrow().clone(), b.0.borrow().clone()),
            (Value::Tuple(a), Value::Tuple(b)) => (a.to_vec(), b.to_vec()),
            (Value::Set(_) | Value::View(_), Value::Set(_) | Value::View(_)) => {
                let (Some(a), Some(b)) = (self.as_set(&a)?, self.as_set(&b)?) else {
                    return Err(self.no_order(sign, left, right));
                };
                let (small, big) = match how {
                    Compare::Less | Compare::LessEqual => (&a, &b),
                    _ => (&b, &a),
                };
                let is_proper = matches!(how, Compare::Less | Compare::Greater);
                let fits = !is_proper || small.borrow().len() < big.borrow().len();
                return Ok(Value::Bool(fits && self.is_part(small, big)?));
            }
            _ => return Err(self.no_order(sign, left, right)),
        };
        for (a, b) in a.iter().zip(&b) {
            if !self.deeper(|| self.same_or_equal(a, b))? {
                return self.deeper(|| self.order(how, a, b));
            }
        }
        Ok(Value::Bool(fits(a.len().cmp(&b.len()))))
    }

    fn no_order(&self, sign: &str, left: &Value, right: &Value) -> Value {
        let (a, b) = (self.type_name(left), self.type_name(right));
        let message = format!("'{sign}' not supported between instances of '{a}' and '{b}'");
        self.type_error(message)
    }

    pub fn is_less(&self, left: &Value, right: &Value) -> Outcome<bool> {
        match (left, right) {
            (Value::Int(left), Value::Int(right)) => Ok(left < right),
            (Value::Text(left), Value::Text(right)) => Ok(left.as_str() < right.as_str()),
            _ => {
                let result = self.order(Compare::Less, left, right)?;
                self.truth(&result)
            }
        }
    }

    pub fn is_more(&self, left: &Value, right: &Value) -> Outcome<bool> {
        match (left, right) {
            (Value::Int(left), Value::Int(right)) => Ok(left > right),
            _ => {
                let result = self.order(Compare::Greater, left, right)?;
                self.truth(&result)
            }
        }
    }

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
            Value::Bytes(bytes) => super::text::hash_bytes(bytes),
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

/// Compares numbers of any kind. There is no order if one of them is not a number.
pub fn order_numbers(left: &Number, right: &Number) -> Option<Ordering> {
    let with_float = |whole: &Number, float: f64| {
        if !float.is_finite() {
            return 0.0f64.partial_cmp(&float);
        }
        let below = floats::floor(float);
        let order = whole.big()?.as_ref().cmp(&Big::from_float(below));
        // Something after the point makes the float bigger.
        Some(order.then(if float > below {
            Ordering::Less
        } else {
            Ordering::Equal
        }))
    };
    match (left, right) {
        (Number::Int(left), Number::Int(right)) => Some(left.cmp(right)),
        (Number::Float(left), Number::Float(right)) => left.partial_cmp(right),
        (Number::Float(left), right) => with_float(right, *left).map(Ordering::reverse),
        (left, Number::Float(right)) => with_float(left, *right),
        (left, right) => Some(left.big()?.cmp(&right.big()?)),
    }
}

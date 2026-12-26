//! Which values are the same, and which come first.

use super::Number;
use crate::reading::tree::Compare;
use crate::running::machine::Machine;
use crate::values::big::Big;
use crate::values::dict::Dict;
use crate::values::floats;
use crate::values::value::{Outcome, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::cmp::Ordering;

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

impl Machine {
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

    pub(super) fn equal_value(&self, left: &Value, right: &Value) -> Outcome {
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

    pub(super) fn plain_equal(&self, left: &Value, right: &Value) -> Outcome<bool> {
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

    pub(super) fn all_equal(&self, left: &[Value], right: &[Value]) -> Outcome<bool> {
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
    pub(super) fn order(&self, how: Compare, left: &Value, right: &Value) -> Outcome {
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

    pub(super) fn no_order(&self, sign: &str, left: &Value, right: &Value) -> Value {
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
}

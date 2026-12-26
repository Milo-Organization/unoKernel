//! Whole numbers.

use super::{add, add_for_class};
use crate::reading::tree::{Binary, Unary};
use crate::running::machine::Machine;
use crate::running::operate::Number;
use crate::values::big::Big;
use crate::values::floats;
use crate::values::show::quoted;
use crate::values::value::{Class, Given, Outcome, Takes, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;

/// Reads a whole number, with spaces around it and `_` between digits. A base of zero
/// means that the text says it, like `0x10`.
pub fn parse(text: &str, base: u32) -> Option<Big> {
    let text = text.trim();
    let is_negative = text.starts_with('-');
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let lower = digits.to_lowercase();
    let starts = [("0x", 16), ("0o", 8), ("0b", 2)];
    let found = starts
        .iter()
        .find(|(start, own)| lower.starts_with(start) && (base == 0 || base == *own));
    let (rest, base) = match found {
        Some((_, own)) => (lower[2..].strip_prefix('_').unwrap_or(&lower[2..]), *own),
        None if base == 0 => {
            if lower.starts_with('0') && lower.bytes().any(|byte| (b'1'..=b'9').contains(&byte)) {
                return None;
            }
            (&lower[..], 10)
        }
        None => (&lower[..], base),
    };
    let is_whole = !rest.is_empty()
        && !rest.starts_with('_')
        && !rest.ends_with('_')
        && !rest.contains("__")
        && rest
            .chars()
            .all(|letter| letter == '_' || letter.is_digit(base));
    if !is_whole {
        return None;
    }
    let clean: String = rest.chars().filter(|letter| *letter != '_').collect();
    let number = Big::parse(&clean, base);
    Some(if is_negative {
        number.negative()
    } else {
        number
    })
}

pub fn make(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    let [value, base] = given.fixed(machine, "int", ["x", "base"], 0)?;
    if value.is_missing() {
        return Ok(machine.wrap(class, Value::Int(0)));
    }
    let text = match value.plain() {
        Value::Text(text) => Some(String::from(text.as_str())),
        Value::Bytes(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        _ => None,
    };
    let result = if let Some(text) = text {
        let base = if base.is_missing() {
            10
        } else {
            machine.index(&base)?
        };
        if base != 0 && !(2..=36).contains(&base) {
            return Err(machine.value_error("int() base must be >= 2 and <= 36, or 0"));
        }
        match parse(&text, base as u32) {
            Some(number) => number.into(),
            None => {
                let text = machine.show(&value.plain())?;
                let message = format!("invalid literal for int() with base {base}: {text}");
                return Err(machine.value_error(message));
            }
        }
    } else if base.is_missing() {
        machine.to_whole(&value)?
    } else {
        return Err(machine.type_error("int() can't convert non-string with explicit base"));
    };
    Ok(machine.wrap(class, result))
}

pub fn make_bool(machine: &Machine, _: &Rc<Class>, given: Given) -> Outcome {
    if given.list.len() > 1 {
        let count = given.list.len();
        return Err(machine.type_error(format!("bool expected at most 1 argument, got {count}")));
    }
    let [value] = given.fixed(machine, "bool", ["object"], 0)?;
    Ok(machine.truth(&value)?.into())
}

impl Machine {
    /// Leaves out what is after the point.
    pub fn to_whole(&self, value: &Value) -> Outcome {
        for name in [&self.names.int, &self.names.index, &self.names.trunc] {
            if let Some(result) = self.call_own(value, name, vec![])? {
                return Ok(result);
            }
        }
        match value.number() {
            Some(Number::Int(number)) => Ok(Value::Int(number)),
            Some(Number::Big(number)) => Ok(Value::Big(number)),
            Some(Number::Float(number)) if number.is_nan() => {
                Err(self.value_error("cannot convert float NaN to integer"))
            }
            Some(Number::Float(number)) if number.is_infinite() => {
                Err(self.error("OverflowError", "cannot convert float infinity to integer"))
            }
            Some(Number::Float(number)) => Ok(Big::from_float(number).into()),
            None => {
                let name = self.type_name(value);
                Err(self.type_error(format!(
                    "int() argument must be a string, a bytes-like object or a real number, not '{name}'"
                )))
            }
        }
    }

    pub fn absolute(&self, value: &Value) -> Outcome {
        if let Some(result) = self.call_own(value, &self.names.abs, vec![])? {
            return Ok(result);
        }
        match value.number() {
            Some(Number::Int(number)) if number >= 0 => Ok(Value::Int(number)),
            Some(Number::Int(_)) => self.unary(Unary::Minus, &value.plain()),
            Some(Number::Big(number)) => Ok(number.absolute().into()),
            Some(Number::Float(number)) => Ok(Value::Float(number.abs())),
            None => {
                let name = self.type_name(value);
                Err(self.type_error(format!("bad operand type for abs(): '{name}'")))
            }
        }
    }

    pub fn round(&self, value: &Value, digits: &Value) -> Outcome {
        let arguments = if digits.is_none() {
            vec![]
        } else {
            vec![digits.clone()]
        };
        if let Some(result) = self.call_own(value, &self.names.round, arguments)? {
            return Ok(result);
        }
        match value.number() {
            Some(Number::Float(number)) => {
                if digits.is_none() {
                    return self.to_whole(&Value::Float(floats::round_even(number)));
                }
                Ok(Value::Float(floats::round_to(number, self.index(digits)?)))
            }
            Some(_) => {
                let whole = self.integer(value)?;
                let digits = if digits.is_none() {
                    0
                } else {
                    self.index(digits)?
                };
                if digits >= 0 {
                    return Ok(whole);
                }
                // To the nearest one, and to an even one from the middle.
                let step = Big::from(10).power(digits.unsigned_abs());
                let (times, rest) = self.big(&whole)?.divide(&step);
                let double = rest.shift_left(1);
                let is_up = double > step || (double == step && times.is_odd());
                let times = if is_up { times.add(&1.into()) } else { times };
                Ok(times.multiply(&step).into())
            }
            None => {
                let name = self.type_name(value);
                Err(self.type_error(format!("type {name} doesn't define __round__ method")))
            }
        }
    }

    pub fn divide_both(&self, left: &Value, right: &Value) -> Outcome {
        if let Some(result) = self.call_own(left, &self.names.divmod, vec![right.clone()])? {
            return Ok(result);
        }
        let result = self.binary(Binary::FloorDivide, left, right)?;
        let rest = self.binary(Binary::Modulo, left, right)?;
        Ok(Value::tuple(vec![result, rest]))
    }

    /// `pow(base, power, modulus)`
    pub fn power(&self, base: &Value, power: &Value, modulus: &Value) -> Outcome {
        if modulus.is_none() {
            return self.binary(Binary::Power, base, power);
        }
        let (mut base, power, modulus) = (self.big(base)?, self.big(power)?, self.big(modulus)?);
        if modulus.is_zero() {
            return Err(self.value_error("pow() 3rd argument cannot be 0"));
        }
        base = base.divide(&modulus).1;
        if power.is_negative() {
            // Euclid's way finds the number that gives one.
            let (mut old, mut now) = (base, modulus.clone());
            let (mut old_factor, mut factor) = (Big::from(1), Big::default());
            while !now.is_zero() {
                let (times, rest) = old.divide(&now);
                (old, now) = (now, rest);
                let next = old_factor.subtract(&times.multiply(&factor));
                (old_factor, factor) = (factor, next);
            }
            if old.absolute() != Big::from(1) {
                let message = "base is not invertible for the given modulus";
                return Err(self.value_error(message));
            }
            base = old_factor.multiply(&old).divide(&modulus).1;
        }
        let power = power.absolute();
        let mut result = Big::from(1).divide(&modulus).1;
        for bit in (0..power.bits()).rev() {
            result = result.multiply(&result).divide(&modulus).1;
            if power.shift_right(bit).is_odd() {
                result = result.multiply(&base).divide(&modulus).1;
            }
        }
        Ok(result.into())
    }
}

/// `little` or `big`, for the order of bytes.
fn is_little(machine: &Machine, order: &Value) -> Outcome<bool> {
    match order.as_text() {
        None if order.is_missing() => Ok(false),
        Some(order) if order.as_str() == "little" => Ok(true),
        Some(order) if order.as_str() == "big" => Ok(false),
        _ => Err(machine.value_error("byteorder must be either 'little' or 'big'")),
    }
}

pub fn prepare(machine: &Machine) {
    let int = &machine.types.int;
    add(
        machine,
        int,
        Takes::Inner,
        &[
            ("bit_length", |machine, mut given| {
                Ok(machine.big(&given.this())?.bits().into())
            }),
            ("bit_count", |machine, mut given| {
                Ok(Value::Int(machine.big(&given.this())?.ones().into()))
            }),
            ("conjugate", |machine, mut given| {
                machine.integer(&given.this())
            }),
            ("is_integer", |_, _| Ok(true.into())),
            ("as_integer_ratio", |machine, mut given| {
                Ok(Value::tuple(vec![
                    machine.integer(&given.this())?,
                    Value::Int(1),
                ]))
            }),
            ("to_bytes", |machine, mut given| {
                let this = given.this();
                let names = ["length", "byteorder", "signed"];
                let [length, order, signed] = given.fixed(machine, "to_bytes", names, 0)?;
                let length = if length.is_missing() {
                    1
                } else {
                    machine.index(&length)?
                };
                let number = machine.big(&this)?;
                let is_signed = machine.truth(&signed)?;
                if number.is_negative() && !is_signed {
                    let message = "can't convert negative int to unsigned";
                    return Err(machine.error("OverflowError", message));
                }
                let Some(mut bytes) = number.bytes(length.max(0) as usize, is_signed) else {
                    return Err(machine.error("OverflowError", "int too big to convert"));
                };
                if !is_little(machine, &order)? {
                    bytes.reverse();
                }
                Ok(Value::bytes(bytes))
            }),
        ],
    );
    add_for_class(
        machine,
        int,
        &[("from_bytes", |machine, mut given| {
            given.this();
            let names = ["bytes", "byteorder", "signed"];
            let [bytes, order, signed] = given.fixed(machine, "from_bytes", names, 1)?;
            let mut bytes = super::bytes::bytes_of(machine, &bytes)?;
            if !is_little(machine, &order)? {
                bytes.reverse();
            }
            Ok(Big::from_bytes(&bytes, machine.truth(&signed)?).into())
        })],
    );
}

/// Text that says a value is wrong, for others that read numbers.
pub fn not_a_number(machine: &Machine, text: &str) -> Value {
    machine.value_error(format!(
        "could not convert string to float: {}",
        quoted(text)
    ))
}

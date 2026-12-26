//! Numbers with a point.

use super::{add, add_for_class};
use crate::running::machine::Machine;
use crate::running::operate::Number;
use crate::values::big::Big;
use crate::values::floats;
use crate::values::value::{Class, Given, Outcome, Takes, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;

pub fn make(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    let [value] = given.fixed(machine, "float", ["x"], 0)?;
    let text = match value.plain() {
        Value::Text(text) => Some(String::from(text.as_str())),
        Value::Bytes(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        _ => None,
    };
    let result = if value.is_missing() {
        0.0
    } else if let Some(text) = text {
        floats::parse(&text).ok_or_else(|| super::int::not_a_number(machine, &text))?
    } else {
        machine.float(&value).map_err(|error| {
            if machine.is_error(&error, "TypeError") {
                let name = machine.type_name(&value);
                return machine.type_error(format!(
                    "float() argument must be a string or a real number, not '{name}'"
                ));
            }
            error
        })?
    };
    Ok(machine.wrap(class, Value::Float(result)))
}

fn number(machine: &Machine, given: &mut Given) -> Outcome<f64> {
    machine.float(&given.this())
}

impl Machine {
    /// Two whole numbers whose fraction is exactly this.
    pub fn ratio(&self, number: f64) -> Outcome<(Big, Big)> {
        if !number.is_finite() {
            let kind = if number.is_nan() { "NaN" } else { "Infinity" };
            let class = if number.is_nan() {
                "ValueError"
            } else {
                "OverflowError"
            };
            let kind = if number.is_nan() { kind } else { "infinity" };
            return Err(self.error(class, format!("cannot convert {kind} to integer ratio")));
        }
        let (mut part, mut power) = floats::split(number);
        while floats::floor(part) != part {
            part *= 2.0;
            power -= 1;
        }
        let top = Big::from_float(part);
        Ok(if power >= 0 {
            (top.shift_left(power as usize), 1.into())
        } else {
            (top, Big::from(1).shift_left(-power as usize))
        })
    }
}

fn hex(number: f64) -> String {
    if !number.is_finite() {
        return floats::show(number);
    }
    let sign = if number.is_sign_negative() { "-" } else { "" };
    if number == 0.0 {
        return format!("{sign}0x0.0p+0");
    }
    let bits = number.to_bits();
    let exponent = (bits >> 52 & 0x7FF) as i64;
    let (first, exponent) = if exponent == 0 {
        (0, -1022)
    } else {
        (1, exponent - 1023)
    };
    format!(
        "{sign}0x{first}.{:013x}p{exponent:+}",
        bits & ((1 << 52) - 1)
    )
}

fn from_hex(text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase();
    if matches!(
        text.trim_start_matches(['+', '-']),
        "inf" | "infinity" | "nan"
    ) {
        return floats::parse(&text);
    }
    let is_negative = text.starts_with('-');
    let text = text.trim_start_matches(['+', '-']);
    let text = text.strip_prefix("0x").unwrap_or(text);
    let (digits, power) = text.split_once('p').unwrap_or((text, "0"));
    let mut power: i32 = power.parse().ok()?;
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let all = format!("{whole}{part}");
    if all.is_empty() || !all.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    power -= 4 * part.len() as i32;
    let number = floats::join(Big::parse(&all, 16).float()?, power);
    Some(if is_negative { -number } else { number })
}

pub fn prepare(machine: &Machine) {
    let float = &machine.types.float;
    add(
        machine,
        float,
        Takes::Inner,
        &[
            ("is_integer", |machine, mut given| {
                let number = number(machine, &mut given)?;
                Ok((number.is_finite() && floats::floor(number) == number).into())
            }),
            ("conjugate", |machine, mut given| {
                Ok(number(machine, &mut given)?.into())
            }),
            ("hex", |machine, mut given| {
                Ok(hex(number(machine, &mut given)?).into())
            }),
            ("as_integer_ratio", |machine, mut given| {
                let (top, bottom) = machine.ratio(number(machine, &mut given)?)?;
                Ok(Value::tuple(vec![top.into(), bottom.into()]))
            }),
            ("__floor__", |machine, mut given| {
                let number = floats::floor(number(machine, &mut given)?);
                machine.to_whole(&Value::Float(number))
            }),
            ("__ceil__", |machine, mut given| {
                let number = floats::ceil(number(machine, &mut given)?);
                machine.to_whole(&Value::Float(number))
            }),
        ],
    );
    add_for_class(
        machine,
        float,
        &[
            ("fromhex", |machine, mut given| {
                given.this();
                let [text] = given.fixed(machine, "fromhex", ["string"], 1)?;
                let text = machine.string(&text)?;
                match from_hex(&text) {
                    Some(number) => Ok(number.into()),
                    None => {
                        let message = "invalid hexadecimal floating-point string";
                        Err(machine.value_error(message))
                    }
                }
            }),
            ("from_number", |machine, mut given| {
                given.this();
                let [value] = given.fixed(machine, "from_number", ["number"], 1)?;
                match value.number() {
                    Some(number @ (Number::Int(_) | Number::Big(_) | Number::Float(_))) => {
                        Ok(machine.float_of(&number)?.into())
                    }
                    None => Ok(machine.float(&value)?.into()),
                }
            }),
        ],
    );
}

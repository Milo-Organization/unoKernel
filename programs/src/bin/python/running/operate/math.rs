//! Math with numbers.

use super::Number;
use crate::reading::tree::Binary;
use crate::running::machine::Machine;
use crate::values::big::Big;
use crate::values::floats;
use crate::values::value::{Outcome, Value};
use alloc::vec;
use alloc::vec::Vec;

impl Machine {
    pub(super) fn calculate(
        &self,
        operation: Binary,
        left: Number,
        right: Number,
    ) -> Outcome<Option<Value>> {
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

    pub(super) fn float_power(&self, a: f64, b: f64) -> Outcome {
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
    pub(super) fn whole(
        &self,
        operation: Binary,
        left: &Number,
        right: &Number,
        a: &Big,
        b: &Big,
    ) -> Outcome {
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

    pub(super) fn no_zero(&self) -> Value {
        self.error("ZeroDivisionError", "division by zero")
    }
}

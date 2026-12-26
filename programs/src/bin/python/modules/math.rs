//! The module `math`.

use crate::reading::tree::Binary;
use crate::running::builtins::floats_of;
use crate::running::machine::Machine;
use crate::running::operate::Number;
use crate::values::big::Big;
use crate::values::floats;
use crate::values::types::Entry;
use crate::values::value::{Given, Module, Outcome, Value};
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

fn number(machine: &Machine, given: Given, name: &str) -> Outcome<f64> {
    let [x] = given.fixed(machine, name, ["x"], 1)?;
    machine.float(&x)
}

fn wrong(machine: &Machine) -> Value {
    machine.value_error("math domain error")
}

/// Runs a function on one number. If the result makes no sense, that is an error.
fn simple(machine: &Machine, given: Given, name: &str, function: impl Fn(f64) -> f64) -> Outcome {
    let x = number(machine, given, name)?;
    let result = function(x);
    if result.is_nan() && !x.is_nan() {
        return Err(wrong(machine));
    }
    if result.is_infinite() && x.is_finite() {
        let is_pole = matches!(name, "atanh" | "gamma" | "lgamma" | "log1p");
        return Err(if is_pole {
            wrong(machine)
        } else {
            machine.error("OverflowError", "math range error")
        });
    }
    Ok(result.into())
}

fn logarithm(machine: &Machine, value: &Value, function: impl Fn(f64) -> f64) -> Outcome<f64> {
    let x = match value.number() {
        // Bigger than any float, so its size counts on its own.
        Some(Number::Big(big)) if !big.is_negative() => {
            let shift = big.bits().saturating_sub(64);
            let top = big.shift_right(shift).float().unwrap_or(1.0);
            return Ok(function(top) + shift as f64 * function(2.0));
        }
        _ => machine.float(value)?,
    };
    if x <= 0.0 {
        return Err(machine.value_error(if x.is_nan() {
            "math domain error"
        } else {
            "expected a positive input"
        }));
    }
    Ok(function(x))
}

fn whole(
    machine: &Machine,
    given: Given,
    name: &str,
    own: &str,
    function: impl Fn(f64) -> f64,
) -> Outcome {
    let [x] = given.fixed(machine, name, ["x"], 1)?;
    if let Some(result) = machine.call_own(&x, &machine.text(own), vec![])? {
        return Ok(result);
    }
    match x.number() {
        Some(Number::Float(x)) => machine.to_whole(&function(x).into()),
        Some(_) => machine.integer(&x),
        None => machine.to_whole(&function(machine.float(&x)?).into()),
    }
}

fn bigs(machine: &Machine, given: &Given) -> Outcome<Vec<Big>> {
    given.list.iter().map(|value| machine.big(value)).collect()
}

fn common(mut one: Big, mut two: Big) -> Big {
    while !two.is_zero() {
        let rest = one.divide(&two).1;
        (one, two) = (two, rest);
    }
    one.absolute()
}

/// Multiplies all numbers in a range. Halves of about the same size make that faster.
fn product(from: u64, to: u64) -> Big {
    if from > to {
        return 1.into();
    }
    if to - from < 8 {
        let all = (from..=to).map(|number| Big::from(number as i64));
        return all.fold(1.into(), |all, one| all.multiply(&one));
    }
    let middle = from + (to - from) / 2;
    product(from, middle).multiply(&product(middle + 1, to))
}

fn count(machine: &Machine, value: &Value, name: &str) -> Outcome<u64> {
    let number = machine.index(value)?;
    u64::try_from(number)
        .map_err(|_| machine.value_error(alloc::format!("{name} must be a non-negative integer")))
}

/// Adds numbers without losing anything on the way, after Shewchuk.
fn exact_sum(numbers: &[f64]) -> f64 {
    let mut parts: Vec<f64> = Vec::new();
    for &number in numbers {
        let mut x = number;
        let mut kept = 0;
        for place in 0..parts.len() {
            let mut y = parts[place];
            if x.abs() < y.abs() {
                (x, y) = (y, x);
            }
            let high = x + y;
            let low = y - (high - x);
            if low != 0.0 {
                parts[kept] = low;
                kept += 1;
            }
            x = high;
        }
        parts.truncate(kept);
        parts.push(x);
    }
    if parts.iter().any(|part| !part.is_finite()) {
        return numbers.iter().sum();
    }
    let mut rest = parts.into_iter().rev().peekable();
    let mut high = rest.next().unwrap_or(0.0);
    while let Some(y) = rest.next() {
        let x = high;
        high = x + y;
        let low = y - (high - x);
        if low != 0.0 {
            // From the middle, the next part says which way to round.
            if let Some(next) = rest.peek()
                && (low < 0.0) == (*next < 0.0)
            {
                let double = low * 2.0;
                let more = high + double;
                if double == more - high {
                    high = more;
                }
            }
            break;
        }
    }
    high
}

/// The next float, up or down.
fn neighbor(x: f64, to: f64) -> f64 {
    if x == to || x.is_nan() || to.is_nan() {
        return if x == to { to } else { f64::NAN };
    }
    if x == 0.0 {
        return f64::from_bits(1).copysign(to);
    }
    let is_away = (to > x) == (x > 0.0);
    let bits = x.to_bits();
    f64::from_bits(if is_away { bits + 1 } else { bits - 1 })
}

/// The length of a line, whose parts can be very big or small.
fn length(parts: &[f64]) -> f64 {
    let most = parts.iter().fold(0.0f64, |most, part| most.max(part.abs()));
    if most == 0.0 || !most.is_finite() {
        return if parts.iter().any(|part| part.is_nan()) && most.is_finite() {
            f64::NAN
        } else {
            most
        };
    }
    if let [x, y] = parts {
        return floats::hypot(*x, *y);
    }
    let squares: Vec<f64> = parts
        .iter()
        .map(|part| (part / most) * (part / most))
        .collect();
    most * floats::sqrt(exact_sum(&squares))
}

const FUNCTIONS: &[Entry] = &[
    ("sqrt", |m, g| {
        let x = number(m, g, "sqrt")?;
        if x < 0.0 {
            return Err(m.value_error(alloc::format!(
                "expected a nonnegative input, got {}",
                floats::show(x)
            )));
        }
        Ok(floats::sqrt(x).into())
    }),
    ("cbrt", |m, g| simple(m, g, "cbrt", |x| floats::cbrt(x))),
    ("exp", |m, g| simple(m, g, "exp", floats::exp)),
    ("exp2", |m, g| simple(m, g, "exp2", |x| floats::exp2(x))),
    ("expm1", |m, g| simple(m, g, "expm1", |x| floats::expm1(x))),
    ("log1p", |m, g| simple(m, g, "log1p", |x| floats::log1p(x))),
    ("sin", |m, g| simple(m, g, "sin", |x| floats::sin(x))),
    ("cos", |m, g| simple(m, g, "cos", |x| floats::cos(x))),
    ("tan", |m, g| simple(m, g, "tan", |x| floats::tan(x))),
    ("asin", |m, g| simple(m, g, "asin", |x| floats::asin(x))),
    ("acos", |m, g| simple(m, g, "acos", |x| floats::acos(x))),
    ("atan", |m, g| simple(m, g, "atan", |x| floats::atan(x))),
    ("sinh", |m, g| simple(m, g, "sinh", |x| floats::sinh(x))),
    ("cosh", |m, g| simple(m, g, "cosh", |x| floats::cosh(x))),
    ("tanh", |m, g| simple(m, g, "tanh", |x| floats::tanh(x))),
    ("asinh", |m, g| simple(m, g, "asinh", |x| floats::asinh(x))),
    ("acosh", |m, g| simple(m, g, "acosh", |x| floats::acosh(x))),
    ("atanh", |m, g| simple(m, g, "atanh", floats::atanh)),
    ("erf", |m, g| simple(m, g, "erf", |x| floats::erf(x))),
    ("erfc", |m, g| simple(m, g, "erfc", |x| floats::erfc(x))),
    ("gamma", |m, g| simple(m, g, "gamma", |x| floats::tgamma(x))),
    ("lgamma", |m, g| simple(m, g, "lgamma", floats::log_gamma)),
    ("fabs", |m, g| Ok(number(m, g, "fabs")?.abs().into())),
    ("degrees", |m, g| {
        Ok((number(m, g, "degrees")? * (180.0 / core::f64::consts::PI)).into())
    }),
    ("radians", |m, g| {
        Ok((number(m, g, "radians")? * (core::f64::consts::PI / 180.0)).into())
    }),
    ("isnan", |m, g| Ok(number(m, g, "isnan")?.is_nan().into())),
    ("isinf", |m, g| {
        Ok(number(m, g, "isinf")?.is_infinite().into())
    }),
    ("isfinite", |m, g| {
        Ok(number(m, g, "isfinite")?.is_finite().into())
    }),
    ("ulp", |m, g| {
        let x = number(m, g, "ulp")?.abs();
        Ok(if x.is_finite() {
            (neighbor(x, f64::INFINITY) - x).into()
        } else {
            x.into()
        })
    }),
    ("floor", |m, g| {
        whole(m, g, "floor", "__floor__", |x| floats::floor(x))
    }),
    ("ceil", |m, g| {
        whole(m, g, "ceil", "__ceil__", |x| floats::ceil(x))
    }),
    ("trunc", |m, g| {
        whole(m, g, "trunc", "__trunc__", |x| floats::trunc(x))
    }),
    ("log", |m, g| {
        let [x, base] = g.fixed(m, "log", ["x", "base"], 1)?;
        let result = logarithm(m, &x, |x| floats::log(x))?;
        if base.is_missing() {
            return Ok(result.into());
        }
        let base = logarithm(m, &base, |x| floats::log(x))?;
        if base == 0.0 {
            return Err(m.error("ZeroDivisionError", "division by zero"));
        }
        Ok((result / base).into())
    }),
    ("log2", |m, g| {
        let [x] = g.fixed(m, "log2", ["x"], 1)?;
        Ok(logarithm(m, &x, |x| floats::log2(x))?.into())
    }),
    ("log10", |m, g| {
        let [x] = g.fixed(m, "log10", ["x"], 1)?;
        Ok(logarithm(m, &x, |x| floats::log10(x))?.into())
    }),
    ("pow", |m, g| {
        let [x, y] = g.fixed(m, "pow", ["x", "y"], 2)?;
        let (x, y) = (m.float(&x)?, m.float(&y)?);
        let result = floats::pow(x, y);
        let is_usual = x.is_finite() && y.is_finite();
        if is_usual && (result.is_nan() || (x == 0.0 && y < 0.0)) {
            return Err(wrong(m));
        }
        if is_usual && result.is_infinite() {
            return Err(m.error("OverflowError", "math range error"));
        }
        Ok(result.into())
    }),
    ("atan2", |m, g| {
        let [y, x] = g.fixed(m, "atan2", ["y", "x"], 2)?;
        Ok(floats::atan2(m.float(&y)?, m.float(&x)?).into())
    }),
    ("fmod", |m, g| {
        let [x, y] = g.fixed(m, "fmod", ["x", "y"], 2)?;
        let (x, y) = (m.float(&x)?, m.float(&y)?);
        let result = x % y;
        if result.is_nan() && !x.is_nan() && !y.is_nan() {
            return Err(wrong(m));
        }
        Ok(result.into())
    }),
    ("remainder", |m, g| {
        let [x, y] = g.fixed(m, "remainder", ["x", "y"], 2)?;
        let (x, y) = (m.float(&x)?, m.float(&y)?);
        if y == 0.0 || x.is_infinite() {
            return Err(wrong(m));
        }
        if y.is_infinite() {
            return Ok(x.into());
        }
        let y = y.abs();
        let rest = x.abs() % y;
        let other = y - rest;
        let result = if rest < other {
            rest
        } else if rest > other {
            -other
        } else {
            rest - 2.0 * ((0.5 * (x.abs() - rest)) % y)
        };
        Ok((result * 1.0f64.copysign(x)).into())
    }),
    ("copysign", |m, g| {
        let [x, y] = g.fixed(m, "copysign", ["x", "y"], 2)?;
        Ok(m.float(&x)?.copysign(m.float(&y)?).into())
    }),
    ("nextafter", |m, g| {
        let [x, y] = g.fixed(m, "nextafter", ["x", "y"], 2)?;
        Ok(neighbor(m.float(&x)?, m.float(&y)?).into())
    }),
    ("fma", |m, g| {
        let [x, y, z] = g.fixed(m, "fma", ["x", "y", "z"], 3)?;
        Ok(floats::fma(m.float(&x)?, m.float(&y)?, m.float(&z)?).into())
    }),
    ("modf", |m, g| {
        let x = number(m, g, "modf")?;
        let whole = floats::trunc(x);
        let part = if x.is_infinite() { 0.0 } else { x - whole };
        Ok(Value::tuple(vec![part.copysign(x).into(), whole.into()]))
    }),
    ("frexp", |m, g| {
        let (part, power) = floats::split(number(m, g, "frexp")?);
        Ok(Value::tuple(vec![part.into(), Value::Int(power.into())]))
    }),
    ("ldexp", |m, g| {
        let [x, power] = g.fixed(m, "ldexp", ["x", "i"], 2)?;
        let (x, power) = (m.float(&x)?, m.index(&power)?);
        let result = floats::join(x, power.clamp(-10_000, 10_000) as i32);
        if result.is_infinite() && x.is_finite() {
            return Err(m.error("OverflowError", "math range error"));
        }
        Ok(result.into())
    }),
    ("hypot", |m, g| {
        Ok(length(&floats_of(m, &Value::tuple(g.list))?).into())
    }),
    ("dist", |m, g| {
        let [p, q] = g.fixed(m, "dist", ["p", "q"], 2)?;
        let (p, q) = (floats_of(m, &p)?, floats_of(m, &q)?);
        if p.len() != q.len() {
            let message = "both points must have the same number of dimensions";
            return Err(m.value_error(message));
        }
        let parts: Vec<f64> = p.iter().zip(&q).map(|(p, q)| p - q).collect();
        Ok(length(&parts).into())
    }),
    ("fsum", |m, g| {
        let [all] = g.fixed(m, "fsum", ["seq"], 1)?;
        Ok(exact_sum(&floats_of(m, &all)?).into())
    }),
    ("sumprod", |m, g| {
        let [p, q] = g.fixed(m, "sumprod", ["p", "q"], 2)?;
        let (p, q) = (m.collect(&p)?, m.collect(&q)?);
        if p.len() != q.len() {
            return Err(m.value_error("Inputs are not the same length"));
        }
        let mut total = Value::Int(0);
        for (p, q) in p.iter().zip(&q) {
            total = m.binary(Binary::Add, &total, &m.binary(Binary::Multiply, p, q)?)?;
        }
        Ok(total)
    }),
    ("prod", |m, mut g| {
        let mut total = g.named("start").unwrap_or(Value::Int(1));
        let [all] = g.fixed(m, "prod", ["iterable"], 1)?;
        m.each(&all, |one| {
            total = m.binary(Binary::Multiply, &total, &one)?;
            Ok(true)
        })?;
        Ok(total)
    }),
    ("isclose", |m, mut g| {
        let mut option = |name: &str, usual: f64| match g.named(name) {
            Some(value) => m.float(&value),
            None => Ok(usual),
        };
        let (relative, absolute) = (option("rel_tol", 1e-9)?, option("abs_tol", 0.0)?);
        let [a, b] = g.fixed(m, "isclose", ["a", "b"], 2)?;
        let (a, b) = (m.float(&a)?, m.float(&b)?);
        if a == b {
            return Ok(true.into());
        }
        if a.is_infinite() || b.is_infinite() {
            return Ok(false.into());
        }
        let most = (relative * a.abs().max(b.abs())).max(absolute);
        Ok(((a - b).abs() <= most).into())
    }),
    ("gcd", |m, g| {
        let all = bigs(m, &g)?;
        Ok(all.into_iter().fold(Big::default(), common).into())
    }),
    ("lcm", |m, g| {
        let mut result = Big::from(1);
        for one in bigs(m, &g)? {
            if one.is_zero() {
                return Ok(Value::Int(0));
            }
            let part = common(result.clone(), one.clone());
            result = result.divide(&part).0.multiply(&one.absolute());
        }
        Ok(result.into())
    }),
    ("factorial", |m, g| {
        let [x] = g.fixed(m, "factorial", ["n"], 1)?;
        let number = m.index(&x)?;
        if number < 0 {
            return Err(m.value_error("factorial() not defined for negative values"));
        }
        Ok(product(1, number as u64).into())
    }),
    ("comb", |m, g| {
        let [n, k] = g.fixed(m, "comb", ["n", "k"], 2)?;
        let (n, k) = (count(m, &n, "n")?, count(m, &k, "k")?);
        if k > n {
            return Ok(Value::Int(0));
        }
        let k = k.min(n - k);
        Ok(product(n - k + 1, n).divide(&product(1, k)).0.into())
    }),
    ("perm", |m, g| {
        let [n, k] = g.fixed(m, "perm", ["n", "k"], 1)?;
        let n = count(m, &n, "n")?;
        let k = if k.is_missing() || k.is_none() {
            n
        } else {
            count(m, &k, "k")?
        };
        Ok(if k > n {
            Value::Int(0)
        } else {
            product(n - k + 1, n).into()
        })
    }),
    ("isqrt", |m, g| {
        let [n] = g.fixed(m, "isqrt", ["n"], 1)?;
        let n = m.big(&n)?;
        if n.is_negative() {
            return Err(m.value_error("isqrt() argument must be nonnegative"));
        }
        Ok(n.root().into())
    }),
];

pub fn fill(machine: &Machine, module: &Rc<Module>) {
    super::add(machine, module, FUNCTIONS);
    let mut fields = module.fields.borrow_mut();
    let numbers = [
        ("pi", core::f64::consts::PI),
        ("e", core::f64::consts::E),
        ("tau", core::f64::consts::TAU),
        ("inf", f64::INFINITY),
        ("nan", f64::NAN),
    ];
    for (name, number) in numbers {
        fields.set_text(&machine.text(name), number.into());
    }
}

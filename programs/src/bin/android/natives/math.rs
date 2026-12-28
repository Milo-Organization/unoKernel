//! Functions for numbers.

use super::{double, int, nothing};
use crate::machine::Native;
use crate::machine::class::Kind;

// These come with the compiler, for programs without a system library.
unsafe extern "C" {
    safe fn exp(x: f64) -> f64;
    safe fn expm1(x: f64) -> f64;
    safe fn log(x: f64) -> f64;
    safe fn log10(x: f64) -> f64;
    safe fn log1p(x: f64) -> f64;
    safe fn pow(x: f64, y: f64) -> f64;
    pub safe fn sqrt(x: f64) -> f64;
    safe fn cbrt(x: f64) -> f64;
    safe fn hypot(x: f64, y: f64) -> f64;
    pub safe fn sin(x: f64) -> f64;
    pub safe fn cos(x: f64) -> f64;
    safe fn tan(x: f64) -> f64;
    safe fn asin(x: f64) -> f64;
    safe fn acos(x: f64) -> f64;
    safe fn atan(x: f64) -> f64;
    pub safe fn atan2(y: f64, x: f64) -> f64;
    safe fn sinh(x: f64) -> f64;
    safe fn cosh(x: f64) -> f64;
    safe fn tanh(x: f64) -> f64;
    safe fn floor(x: f64) -> f64;
    safe fn ceil(x: f64) -> f64;
    safe fn rint(x: f64) -> f64;
}

pub fn find(class: &str, name: &str) -> Option<Native> {
    let native: Native = match (class, name) {
        ("java/lang/Math", "sin") => |_, args| double(sin(args.double(0))),
        ("java/lang/Math", "cos") => |_, args| double(cos(args.double(0))),
        ("java/lang/Math", "tan") => |_, args| double(tan(args.double(0))),
        ("java/lang/Math", "asin") => |_, args| double(asin(args.double(0))),
        ("java/lang/Math", "acos") => |_, args| double(acos(args.double(0))),
        ("java/lang/Math", "atan") => |_, args| double(atan(args.double(0))),
        ("java/lang/Math", "atan2") => |_, args| double(atan2(args.double(0), args.double(2))),
        ("java/lang/Math", "sinh") => |_, args| double(sinh(args.double(0))),
        ("java/lang/Math", "cosh") => |_, args| double(cosh(args.double(0))),
        ("java/lang/Math", "tanh") => |_, args| double(tanh(args.double(0))),
        ("java/lang/Math", "exp") => |_, args| double(exp(args.double(0))),
        ("java/lang/Math", "expm1") => |_, args| double(expm1(args.double(0))),
        ("java/lang/Math", "log") => |_, args| double(log(args.double(0))),
        ("java/lang/Math", "log10") => |_, args| double(log10(args.double(0))),
        ("java/lang/Math", "log1p") => |_, args| double(log1p(args.double(0))),
        ("java/lang/Math", "pow") => |_, args| double(power(args.double(0), args.double(2))),
        ("java/lang/Math", "sqrt") => |_, args| double(sqrt(args.double(0))),
        ("java/lang/Math", "cbrt") => |_, args| double(cbrt(args.double(0))),
        ("java/lang/Math", "hypot") => |_, args| double(hypot(args.double(0), args.double(2))),
        ("java/lang/Math", "floor") => |_, args| double(floor(args.double(0))),
        ("java/lang/Math", "ceil") => |_, args| double(ceil(args.double(0))),
        ("java/lang/Math", "rint") => |_, args| double(rint(args.double(0))),
        ("java/lang/Integer", "bitCount") => |_, args| int(args.int(0).count_ones() as i32),
        ("java/lang/Integer", "numberOfLeadingZeros") => {
            |_, args| int(args.int(0).leading_zeros() as i32)
        }
        ("java/lang/Integer", "numberOfTrailingZeros") => {
            |_, args| int(args.int(0).trailing_zeros() as i32)
        }
        ("java/lang/Integer", "reverse") => |_, args| int(args.int(0).reverse_bits()),
        ("java/lang/Integer", "reverseBytes") => |_, args| int(args.int(0).swap_bytes()),
        ("java/lang/Double", "doubleToRawLongBits" | "longBitsToDouble") => {
            |_, args| Ok(args.long(0) as u64)
        }
        ("java/lang/Float", "floatToRawIntBits" | "intBitsToFloat") => |_, args| int(args.int(0)),
        ("java/util/Arrays", "sortNumbers") => |_, args| {
            let array = args.object(0);
            let part = args.int(1) as usize..args.int(2) as usize;
            let Kind::Array(item) = array.class().kind else {
                return nothing();
            };
            match item.name {
                "B" => array.with_items::<i8, _>(|items| items[part].sort_unstable()),
                "C" => array.with_items::<u16, _>(|items| items[part].sort_unstable()),
                "S" => array.with_items::<i16, _>(|items| items[part].sort_unstable()),
                "I" => array.with_items::<i32, _>(|items| items[part].sort_unstable()),
                "J" => array.with_items::<i64, _>(|items| items[part].sort_unstable()),
                "F" => array.with_items::<f32, _>(|items| items[part].sort_by(f32::total_cmp)),
                "D" => array.with_items::<f64, _>(|items| items[part].sort_by(f64::total_cmp)),
                _ => {}
            }
            nothing()
        },
        _ => return None,
    };
    Some(native)
}

/// Java has no answer for one to an endless power, or to none.
fn power(x: f64, y: f64) -> f64 {
    if y.is_nan() || (x.abs() == 1.0 && y.is_infinite()) {
        return f64::NAN;
    }
    pow(x, y)
}

//! Texts, letters, and numbers as texts.

use super::{double, flag, float, int, object};
use crate::machine::errors::throw;
use crate::machine::object::NULL;
use crate::machine::text::{read, read_units, units};
use crate::machine::threads::{Args, Thread};
use crate::machine::{Native, Outcome, machine};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::Cell;

/// The numbers that `java.nio.charset.Charset` has for its kinds.
mod charset {
    pub const UTF_8: i32 = 0;
    pub const LATIN: i32 = 1;
    pub const ASCII: i32 = 2;
    pub const LITTLE: i32 = 4;
    pub const MARKED: i32 = 5;
}

pub fn find(class: &str, name: &str) -> Option<Native> {
    let native: Native = match (class, name) {
        ("java/lang/String", "decode") => decode,
        ("java/lang/String", "encode") => encode,
        ("java/lang/String", "isSame") => |_, args| {
            let (one, two) = (units(args.object(0)), units(args.object(1)));
            let same = |one: u16, two: u16| one == two || (args.flag(2) && fold(one) == fold(two));
            let mut pairs = one.iter().zip(two);
            flag(one.len() == two.len() && pairs.all(|(one, two)| same(one.get(), two.get())))
        },
        ("java/lang/String", "makeHash") => |_, args| {
            let units = units(args.object(0)).iter().map(Cell::get);
            int(units.fold(0_i32, |hash, unit| {
                hash.wrapping_mul(31).wrapping_add(unit.into())
            }))
        },
        ("java/lang/String", "compareTo") => |thread, args| {
            if args.object(1).is_null() {
                return throw(thread, "java/lang/NullPointerException", "");
            }
            let (one, two) = (units(args.object(0)), units(args.object(1)));
            let mut pairs = one.iter().zip(two);
            let different = pairs.find(|(one, two)| one.get() != two.get());
            int(match different {
                Some((one, two)) => i32::from(one.get()) - i32::from(two.get()),
                None => one.len() as i32 - two.len() as i32,
            })
        },
        ("java/lang/String", "find") => |_, args| {
            let (text, part) = (units(args.object(0)), units(args.object(1)));
            let start = args.int(2).max(0) as usize;
            if part.is_empty() {
                return int(start.min(text.len()) as i32);
            }
            let Some(rest) = text.get(start..) else {
                return int(-1);
            };
            let mut windows = rest.windows(part.len());
            let place = windows.position(|window| {
                window
                    .iter()
                    .zip(part)
                    .all(|(one, two)| one.get() == two.get())
            });
            int(place.map_or(-1, |place| (start + place) as i32))
        },
        ("java/lang/String", "changeCase") => |thread, args| {
            let text = read(args.object(0));
            let changed = if args.flag(1) {
                text.to_uppercase()
            } else {
                text.to_lowercase()
            };
            object(if changed == text {
                args.object(0)
            } else {
                thread.new_text(&changed)?
            })
        },
        ("java/lang/String", "intern") => {
            |thread, args| object(thread.shared_text(read_units(args.object(0)))?)
        }
        ("java/lang/Character", "is") => |_, args| {
            let letter = char::from_u32(args.int(0) as u32).unwrap_or('\0');
            flag(match args.int(1) {
                0 => letter.is_alphabetic(),
                1 => letter.is_numeric() && (letter.is_ascii_digit() || !letter.is_ascii()),
                2 => letter.is_whitespace() && letter != '\u{A0}',
                3 => letter.is_uppercase(),
                _ => letter.is_lowercase(),
            })
        },
        ("java/lang/Character", "change") => |_, args| {
            let Some(letter) = char::from_u32(args.int(0) as u32) else {
                return int(args.int(0));
            };
            int(change(letter, args.flag(1)) as i32)
        },
        ("java/lang/Long", "toString") => |thread, args| {
            let base = args.int(2).clamp(2, 36) as u32;
            object(thread.new_text(&in_base(args.long(0), base))?)
        },
        ("java/lang/Double", "toString") => {
            |thread, args| object(thread.new_text(&show(args.double(0), false))?)
        }
        ("java/lang/Float", "toString") => {
            |thread, args| object(thread.new_text(&show(args.float(0).into(), true))?)
        }
        ("java/lang/Double", "parse") => |thread, args| double(parse(thread, args)?),
        ("java/lang/Float", "parse") => |thread, args| {
            let text = number_text(thread, args)?;
            float(text.parse().unwrap_or(f32::NAN))
        },
        ("java/util/Formatter", "number") => |thread, args| {
            let text = rounded(args.double(0), args.int(2).max(0) as usize, args.flag(3));
            object(thread.new_text(&text)?)
        },
        _ => return None,
    };
    Some(native)
}

/// A letter in the other case, if that is one letter.
fn change(letter: char, is_upper: bool) -> char {
    let single = |mut letters: alloc::vec::IntoIter<char>| match (letters.next(), letters.next()) {
        (Some(other), None) => other,
        _ => letter,
    };
    if is_upper {
        single(letter.to_uppercase().collect::<Vec<_>>().into_iter())
    } else {
        single(letter.to_lowercase().collect::<Vec<_>>().into_iter())
    }
}

/// Letters that only differ in their case give the same.
fn fold(unit: u16) -> char {
    let letter = char::from_u32(unit.into()).unwrap_or(char::REPLACEMENT_CHARACTER);
    change(change(letter, true), false)
}

fn decode(thread: &Thread, args: Args) -> Outcome {
    let bytes = args.object(0).items::<u8>();
    let (start, count, kind) = (args.int(1) as usize, args.int(2) as usize, args.int(3));
    let Some(bytes) = start
        .checked_add(count)
        .and_then(|end| bytes.get(start..end))
    else {
        return throw(thread, "java/lang/StringIndexOutOfBoundsException", "");
    };
    let bytes: Vec<u8> = bytes.iter().map(Cell::get).collect();
    let units: Vec<u16> = match kind {
        charset::UTF_8 => String::from_utf8_lossy(&bytes).encode_utf16().collect(),
        charset::LATIN => bytes.iter().map(|&byte| byte.into()).collect(),
        charset::ASCII => {
            let units = bytes.iter();
            units
                .map(|&byte| if byte < 128 { byte.into() } else { 0xFFFD })
                .collect()
        }
        _ => {
            let is_little = kind == charset::LITTLE
                || (kind == charset::MARKED && bytes.starts_with(&[0xFF, 0xFE]));
            let is_marked = kind == charset::MARKED
                && (bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]));
            let pairs = bytes[if is_marked { 2 } else { 0 }..].as_chunks::<2>().0;
            let read = if is_little {
                u16::from_le_bytes
            } else {
                u16::from_be_bytes
            };
            pairs.iter().map(|&pair| read(pair)).collect()
        }
    };
    let array = thread.make_array(machine().known().letters, units.len())?;
    array.with_items::<u16, _>(|items| items.copy_from_slice(&units));
    object(array)
}

fn encode(thread: &Thread, args: Args) -> Outcome {
    let (text, kind) = (args.object(0), args.int(1));
    if text.is_null() {
        return object(NULL);
    }
    let units = read_units(text);
    let most = match kind {
        charset::LATIN => 255,
        _ => 127,
    };
    let bytes: Vec<u8> = match kind {
        charset::UTF_8 => {
            let letters = char::decode_utf16(units.iter().copied());
            letters
                .map(|letter| letter.unwrap_or('?'))
                .collect::<String>()
                .into_bytes()
        }
        charset::LATIN | charset::ASCII => units
            .iter()
            .map(|&unit| if unit <= most { unit as u8 } else { b'?' })
            .collect(),
        charset::LITTLE => units.iter().flat_map(|unit| unit.to_le_bytes()).collect(),
        _ => {
            let mark = (kind == charset::MARKED).then_some(0xFEFF);
            mark.iter()
                .chain(&units)
                .flat_map(|unit: &u16| unit.to_be_bytes())
                .collect()
        }
    };
    object(super::files::byte_array(thread, &bytes)?)
}

pub fn in_base(value: i64, base: u32) -> String {
    let mut digits = Vec::new();
    let mut rest = value.unsigned_abs();
    loop {
        let digit = (rest % u64::from(base)) as u32;
        digits.push(char::from_digit(digit, base).unwrap_or('0'));
        rest /= u64::from(base);
        if rest == 0 {
            break;
        }
    }
    if value < 0 {
        digits.push('-');
    }
    digits.iter().rev().collect()
}

/// The digits that a number needs, and the power of ten of the first one.
fn digits(value: f64, is_float: bool) -> (Vec<u8>, i32) {
    let mut text = if is_float {
        format!("{:e}", value as f32)
    } else {
        format!("{value:e}")
    };
    // Java writes two digits at least, and takes the nearest ones.
    if !text.contains('.') {
        let longer = format!("{value:.1e}");
        let is_same = if is_float {
            longer.parse() == Ok(value as f32)
        } else {
            longer.parse() == Ok(value)
        };
        if is_same && !longer.contains(".0") {
            text = longer;
        }
    }
    let (front, power) = text.split_once('e').unwrap_or((&text, "0"));
    let digits = front.bytes().filter(u8::is_ascii_digit).collect();
    (digits, power.parse().unwrap_or(0))
}

/// A number as Java writes it.
pub fn show(value: f64, is_float: bool) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value.is_infinite() {
        return format!("{sign}Infinity");
    }
    if value == 0.0 {
        return format!("{sign}0.0");
    }
    let size = value.abs();
    if (1e-3..1e7).contains(&size) {
        let text = if is_float {
            (size as f32).to_string()
        } else {
            size.to_string()
        };
        let end = if text.contains('.') { "" } else { ".0" };
        return format!("{sign}{text}{end}");
    }
    let (digits, power) = digits(size, is_float);
    let digits = String::from_utf8(digits).unwrap_or_default();
    let (first, rest) = digits.split_at(1);
    let rest = if rest.is_empty() { "0" } else { rest };
    format!("{sign}{first}.{rest}E{power}")
}

/// A number with so many digits behind the point. Halves go up, as Java does it.
pub fn rounded(value: f64, count: usize, has_exponent: bool) -> String {
    let (mut digits, mut power) = if value == 0.0 {
        (alloc::vec![b'0'], 0)
    } else {
        digits(value, false)
    };
    // How many of the digits stay.
    let kept = count as i64 + 1 + if has_exponent { 0 } else { i64::from(power) };
    if kept < 0 {
        digits = alloc::vec![b'0'];
        power = 0;
    } else if (kept as usize) < digits.len() {
        let goes_up = digits[kept as usize] >= b'5';
        digits.truncate(kept as usize);
        if goes_up {
            let nines = digits
                .iter()
                .rev()
                .take_while(|&&digit| digit == b'9')
                .count();
            let left = digits.len() - nines;
            digits.truncate(left);
            match digits.last_mut() {
                Some(digit) => *digit += 1,
                None => {
                    digits.push(b'1');
                    power += 1;
                }
            }
        } else if digits.is_empty() {
            digits.push(b'0');
            power = 0;
        }
    }
    let digit = |place: i64| {
        let digit = usize::try_from(place)
            .ok()
            .and_then(|place| digits.get(place));
        char::from(digit.copied().unwrap_or(b'0'))
    };
    let first = if has_exponent { 0 } else { i64::from(power) };
    let mut text = String::new();
    for place in (0..=first.max(0)).rev() {
        text.push(digit(first - place));
    }
    if count > 0 {
        text.push('.');
        (1..=count as i64).for_each(|place| text.push(digit(first + place)));
    }
    if has_exponent {
        text.push_str(&format!(
            "e{}{:02}",
            if power < 0 { '-' } else { '+' },
            power.abs()
        ));
    }
    text
}

/// A text with a number in it that Rust understands too.
fn number_text(thread: &Thread, args: Args) -> Outcome<String> {
    let Some(text) = args.object(0).some() else {
        return throw(thread, "java/lang/NullPointerException", "");
    };
    let all = read(text);
    let trimmed = all.trim();
    let body = trimmed.trim_start_matches(['+', '-']);
    if body == "NaN" || body == "Infinity" {
        return Ok(trimmed.into());
    }
    let short = trimmed.trim_end_matches(['f', 'F', 'd', 'D']);
    let is_right = body.starts_with(|first: char| first.is_ascii_digit() || first == '.')
        && short.parse::<f64>().is_ok();
    if !is_right {
        let message = if all.is_empty() {
            "empty String".into()
        } else {
            format!("For input string: \"{all}\"")
        };
        return throw(thread, "java/lang/NumberFormatException", &message);
    }
    Ok(short.into())
}

fn parse(thread: &Thread, args: Args) -> Outcome<f64> {
    Ok(number_text(thread, args)?.parse().unwrap_or(f64::NAN))
}

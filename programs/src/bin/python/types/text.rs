//! The methods of text.

use super::super::machine::Machine;
use super::super::show;
use super::super::text::Text;
use super::super::value::*;
use super::{Entry, add};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

pub fn make(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    let [value, encoding, errors] =
        given.fixed(machine, "str", ["object", "encoding", "errors"], 0)?;
    let text = if value.is_missing() {
        String::new()
    } else if encoding.is_missing() && errors.is_missing() {
        if class.is_built_in && matches!(value, Value::Text(_)) {
            return Ok(value);
        }
        machine.string(&value)?
    } else {
        let encoding = encoding_of(machine, &encoding)?;
        let errors = encoding_of(machine, &errors)?;
        machine.decode(
            &super::bytes::bytes_of(machine, &value)?,
            &encoding,
            &errors,
        )?
    };
    Ok(machine.wrap(class, text.into()))
}

fn encoding_of(machine: &Machine, value: &Value) -> Outcome<String> {
    match value.as_text() {
        Some(text) => Ok(text.as_str().into()),
        None if value.is_missing() || value.is_none() => Ok(String::new()),
        None => {
            let name = machine.type_name(value);
            Err(machine.type_error(format!("str() argument 'encoding' must be str, not {name}")))
        }
    }
}

/// The object of a method, which is text.
fn text(machine: &Machine, given: &mut Given) -> Outcome<Rc<Text>> {
    let this = given.this();
    this.as_text()
        .ok_or_else(|| super::wrong_object(machine, "str", &this))
}

pub fn text_of(machine: &Machine, value: &Value) -> Outcome<Rc<Text>> {
    value.as_text().ok_or_else(|| {
        let name = machine.type_name(value);
        machine.type_error(format!("argument must be str, not {name}"))
    })
}

/// For methods without arguments.
fn simple(
    machine: &Machine,
    mut given: Given,
    name: &str,
    action: impl Fn(&str) -> Value,
) -> Outcome {
    let text = text(machine, &mut given)?;
    given.fixed::<0>(machine, &format!("str.{name}"), [], 0)?;
    Ok(action(text.as_str()))
}

fn all(text: &str, fits: impl Fn(char) -> bool) -> Value {
    Value::Bool(!text.is_empty() && text.chars().all(fits))
}

/// Python counts a few more characters as space.
pub fn is_space(letter: char) -> bool {
    letter.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&letter)
}

fn swap_first(text: &str, is_title: bool) -> String {
    let mut result = String::with_capacity(text.len());
    let mut is_start = true;
    for letter in text.chars() {
        if is_start {
            result.extend(letter.to_uppercase());
        } else {
            result.extend(letter.to_lowercase());
        }
        is_start = is_title && !letter.is_alphabetic();
    }
    result
}

fn is_case(text: &str, own: fn(char) -> bool, other: fn(char) -> bool) -> Value {
    Value::Bool(text.chars().any(own) && !text.chars().any(other))
}

fn is_title(text: &str) -> bool {
    let mut has_any = false;
    let mut before = false;
    for letter in text.chars() {
        if (letter.is_uppercase() && before) || (letter.is_lowercase() && !before) {
            return false;
        }
        before = letter.is_uppercase() || letter.is_lowercase();
        has_any |= before;
    }
    has_any
}

pub fn is_identifier(text: &str) -> bool {
    let is_first = |letter: char| letter == '_' || letter.is_alphabetic();
    text.starts_with(is_first)
        && text
            .chars()
            .all(|letter| is_first(letter) || letter.is_alphanumeric())
}

/// The part of a text between two places, which can count from the end. Returns the part,
/// and where it starts in bytes.
fn part<'a>(
    machine: &Machine,
    text: &'a Text,
    start: &Value,
    end: &Value,
) -> Outcome<Option<(&'a str, usize)>> {
    let slice = [start.clone().or_none(), end.clone().or_none(), Value::None];
    let count = text.count();
    let part = machine.part(&slice, count)?;
    // An empty part can still be behind the end.
    if part.count == 0 && !start.is_missing() && !start.is_none() {
        let start = machine.index(start)?;
        let start = if start < 0 {
            (start + count as i64).max(0)
        } else {
            start
        };
        let end = match end {
            Value::Missing | Value::None => count as i64,
            _ => machine.index(end)?,
        };
        let end = if end < 0 {
            end + count as i64
        } else {
            end.min(count as i64)
        };
        if start > end {
            return Ok(None);
        }
    }
    let start = part.start as usize;
    Ok(Some((
        text.part(start, start + part.count),
        text.byte_at(start),
    )))
}

fn find(machine: &Machine, mut given: Given, name: &str, is_last: bool) -> Outcome<Option<usize>> {
    let text = text(machine, &mut given)?;
    let [wanted, start, end] = given.fixed(machine, name, ["sub", "start", "end"], 1)?;
    let wanted = text_of(machine, &wanted)?;
    let Some((part, offset)) = part(machine, &text, &start, &end)? else {
        return Ok(None);
    };
    let found = if is_last {
        part.rfind(wanted.as_str())
    } else {
        part.find(wanted.as_str())
    };
    Ok(found.map(|at| text.place_of(offset + at)))
}

fn found_or_error(machine: &Machine, found: Option<usize>) -> Outcome {
    match found {
        Some(place) => Ok(place.into()),
        None => Err(machine.value_error("substring not found")),
    }
}

/// For `startswith` and `endswith`, which also take a tuple.
fn is_at_end(machine: &Machine, mut given: Given, name: &str, is_start: bool) -> Outcome {
    let text = text(machine, &mut given)?;
    let [wanted, start, end] = given.fixed(machine, name, ["prefix", "start", "end"], 1)?;
    let Some((part, _)) = part(machine, &text, &start, &end)? else {
        return Ok(false.into());
    };
    let all = match &wanted {
        Value::Tuple(all) => all.to_vec(),
        _ => vec![wanted.clone()],
    };
    for wanted in &all {
        let Some(wanted) = wanted.as_text() else {
            let kind = machine.type_name(wanted);
            return Err(machine.type_error(format!(
                "{name} first arg must be str or a tuple of str, not {kind}"
            )));
        };
        let fits = if is_start {
            part.starts_with(wanted.as_str())
        } else {
            part.ends_with(wanted.as_str())
        };
        if fits {
            return Ok(true.into());
        }
    }
    Ok(false.into())
}

fn strip(machine: &Machine, mut given: Given, name: &str, left: bool, right: bool) -> Outcome {
    let text = text(machine, &mut given)?;
    let [letters] = given.fixed(machine, name, ["chars"], 0)?;
    let letters = match &letters {
        Value::Missing | Value::None => None,
        letters => Some(text_of(machine, letters)?),
    };
    let fits = |letter: char| match &letters {
        Some(letters) => letters.as_str().contains(letter),
        None => is_space(letter),
    };
    let mut result = text.as_str();
    if left {
        result = result.trim_start_matches(fits);
    }
    if right {
        result = result.trim_end_matches(fits);
    }
    Ok(if result.len() == text.as_str().len() {
        Value::Text(text)
    } else {
        result.into()
    })
}

/// Splits at spaces, or at a text.
fn split(machine: &Machine, mut given: Given, name: &str, is_last: bool) -> Outcome {
    let text = text(machine, &mut given)?;
    let [separator, most] = given.fixed(machine, name, ["sep", "maxsplit"], 0)?;
    let most = if most.is_missing() {
        -1
    } else {
        machine.index(&most)?
    };
    let most = usize::try_from(most).unwrap_or(usize::MAX - 1);
    let text = text.as_str();
    let mut parts: Vec<Value> = Vec::new();
    if separator.is_missing() || separator.is_none() {
        let mut rest = if is_last {
            text.trim_end_matches(is_space)
        } else {
            text.trim_start_matches(is_space)
        };
        while !rest.is_empty() && parts.len() < most {
            if is_last {
                let at = rest
                    .rfind(is_space)
                    .map(|at| at + rest[at..].chars().next().map_or(0, char::len_utf8));
                parts.push(rest[at.unwrap_or(0)..].into());
                rest = rest[..at.unwrap_or(0)].trim_end_matches(is_space);
            } else {
                let at = rest.find(is_space).unwrap_or(rest.len());
                parts.push(rest[..at].into());
                rest = rest[at..].trim_start_matches(is_space);
            }
        }
        if !rest.is_empty() {
            parts.push(rest.into());
        }
    } else {
        let separator = text_of(machine, &separator)?;
        if separator.count() == 0 {
            return Err(machine.value_error("empty separator"));
        }
        if is_last {
            parts = text
                .rsplitn(most + 1, separator.as_str())
                .map(Value::from)
                .collect();
        } else {
            parts = text
                .splitn(most + 1, separator.as_str())
                .map(Value::from)
                .collect();
        }
    }
    if is_last {
        parts.reverse();
    }
    Ok(Value::list(parts))
}

fn partition(machine: &Machine, mut given: Given, name: &str, is_last: bool) -> Outcome {
    let text = text(machine, &mut given)?;
    let [separator] = given.fixed(machine, name, ["sep"], 1)?;
    let sign = text_of(machine, &separator)?;
    if sign.count() == 0 {
        return Err(machine.value_error("empty separator"));
    }
    let all = text.as_str();
    let found = if is_last {
        all.rsplit_once(sign.as_str())
    } else {
        all.split_once(sign.as_str())
    };
    Ok(Value::tuple(match found {
        Some((before, after)) => vec![before.into(), separator, after.into()],
        None if is_last => vec!["".into(), "".into(), Value::Text(text)],
        None => vec![Value::Text(text), "".into(), "".into()],
    }))
}

/// Makes text wider. The first number is how much of the room goes to the left.
fn pad(
    machine: &Machine,
    mut given: Given,
    name: &str,
    left: fn(usize, usize) -> usize,
) -> Outcome {
    let text = text(machine, &mut given)?;
    let [width, fill] = given.fixed(machine, name, ["width", "fillchar"], 1)?;
    let width = machine.index(&width)?.max(0) as usize;
    let fill = if fill.is_missing() { " ".into() } else { fill };
    let fill = text_of(machine, &fill)?;
    if fill.count() != 1 {
        let message = "The fill character must be exactly one character long";
        return Err(machine.type_error(message));
    }
    if width <= text.count() {
        return Ok(Value::Text(text));
    }
    let room = width - text.count();
    let left = left(room, width);
    let (before, after) = (
        fill.as_str().repeat(left),
        fill.as_str().repeat(room - left),
    );
    Ok(format!("{before}{}{after}", text.as_str()).into())
}

fn join(machine: &Machine, mut given: Given) -> Outcome {
    let separator = text(machine, &mut given)?;
    let [items] = given.fixed(machine, "str.join", ["iterable"], 1)?;
    let items = machine.collect(&items).map_err(|error| {
        if machine.is_error(&error, "TypeError") && matches!(items, Value::Int(_) | Value::None) {
            return machine.type_error("can only join an iterable");
        }
        error
    })?;
    let mut result = String::new();
    for (place, item) in items.iter().enumerate() {
        if place > 0 {
            result.push_str(separator.as_str());
        }
        let Some(item) = item.as_text() else {
            let name = machine.type_name(item);
            let message = format!("sequence item {place}: expected str instance, {name} found");
            return Err(machine.type_error(message));
        };
        result.push_str(item.as_str());
    }
    Ok(result.into())
}

fn replace(machine: &Machine, mut given: Given) -> Outcome {
    let text = text(machine, &mut given)?;
    let [old, new, count] = given.fixed(machine, "replace", ["old", "new", "count"], 2)?;
    let (old, new) = (text_of(machine, &old)?, text_of(machine, &new)?);
    let count = if count.is_missing() {
        -1
    } else {
        machine.index(&count)?
    };
    let text = text.as_str();
    Ok(match usize::try_from(count) {
        Ok(count) => text.replacen(old.as_str(), new.as_str(), count).into(),
        Err(_) => text.replace(old.as_str(), new.as_str()).into(),
    })
}

/// Where lines end, with the length of the end.
pub fn lines(text: &str, keeps_ends: bool) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut letters = text.char_indices().peekable();
    while let Some((at, letter)) = letters.next() {
        let is_end = matches!(
            letter,
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}'
                ..='\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        );
        if !is_end {
            continue;
        }
        let mut end = at + letter.len_utf8();
        if letter == '\r' && letters.peek().is_some_and(|(_, next)| *next == '\n') {
            letters.next();
            end += 1;
        }
        lines.push(&text[start..if keeps_ends { end } else { at }]);
        start = end;
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

fn expand_tabs(text: &str, size: usize) -> String {
    let mut result = String::new();
    let mut column = 0;
    for letter in text.chars() {
        match letter {
            '\t' if size > 0 => {
                let count = size - column % size;
                result.extend(core::iter::repeat_n(' ', count));
                column += count;
            }
            '\t' => {}
            '\n' | '\r' => {
                result.push(letter);
                column = 0;
            }
            _ => {
                result.push(letter);
                column += 1;
            }
        }
    }
    result
}

fn translate(machine: &Machine, mut given: Given) -> Outcome {
    let text = text(machine, &mut given)?;
    let [table] = given.fixed(machine, "str.translate", ["table"], 1)?;
    let mut result = String::new();
    for letter in text.as_str().chars() {
        let new = match machine.item(&table, &Value::Int(letter as i64)) {
            Ok(new) => new,
            Err(error) if machine.is_error(&error, "LookupError") => {
                result.push(letter);
                continue;
            }
            Err(error) => return Err(error),
        };
        match &new {
            Value::None => {}
            Value::Int(code) => {
                result.push(char::from_u32(*code as u32).unwrap_or('\u{FFFD}'));
            }
            _ => result.push_str(text_of(machine, &new)?.as_str()),
        }
    }
    Ok(result.into())
}

fn make_table(machine: &Machine, given: Given) -> Outcome {
    let [from, to, without] = given.fixed(machine, "maketrans", ["x", "y", "z"], 1)?;
    let table = core::cell::RefCell::new(super::super::dict::Dict::new());
    if to.is_missing() {
        let Value::Dict(from) = from.plain() else {
            let message = "if you give only one argument to maketrans it must be a dict";
            return Err(machine.type_error(message));
        };
        for (key, value) in from.borrow().iter() {
            let key = match key.as_text() {
                Some(text) => Value::Int(text.character(0).map_or(0, |letter| letter as i64)),
                None => key.clone(),
            };
            machine.put(&table, key, value.clone())?;
        }
    } else {
        let (from, to) = (text_of(machine, &from)?, text_of(machine, &to)?);
        if from.count() != to.count() {
            let message = "the first two maketrans arguments must have equal length";
            return Err(machine.value_error(message));
        }
        for (from, to) in from.as_str().chars().zip(to.as_str().chars()) {
            machine.put(&table, Value::Int(from as i64), Value::Int(to as i64))?;
        }
        if !without.is_missing() {
            for letter in text_of(machine, &without)?.as_str().chars() {
                machine.put(&table, Value::Int(letter as i64), Value::None)?;
            }
        }
    }
    Ok(Value::Dict(Rc::new(table)))
}

impl Machine {
    /// Turns text into bytes.
    pub fn encode(&self, text: &str, encoding: &str, errors: &str) -> Outcome<Vec<u8>> {
        let name = encoding.to_lowercase().replace('_', "-");
        let highest = match name.as_str() {
            "" | "utf-8" | "utf8" => return Ok(text.as_bytes().to_vec()),
            "ascii" | "us-ascii" => 0x7F,
            "latin-1" | "iso-8859-1" | "latin1" => 0xFF,
            "utf-16" | "utf-16-le" | "utf-16-be" => {
                let is_big = name == "utf-16-be";
                let mark = if name == "utf-16" { "\u{FEFF}" } else { "" };
                let units = mark.encode_utf16().chain(text.encode_utf16());
                return Ok(units
                    .flat_map(|unit| {
                        if is_big {
                            unit.to_be_bytes()
                        } else {
                            unit.to_le_bytes()
                        }
                    })
                    .collect());
            }
            _ => return Err(self.error("LookupError", format!("unknown encoding: {encoding}"))),
        };
        let mut result = Vec::new();
        for (place, letter) in text.chars().enumerate() {
            let code = letter as u32;
            if code <= highest {
                result.push(code as u8);
                continue;
            }
            match errors {
                "ignore" => {}
                "replace" => result.push(b'?'),
                "backslashreplace" => {
                    result.extend_from_slice(show::only_ascii(&String::from(letter)).as_bytes());
                }
                _ => {
                    let shown = show::only_ascii(&String::from(letter));
                    return Err(self.error(
                        "UnicodeEncodeError",
                        format!(
                            "'{encoding}' codec can't encode character '{shown}' in position {place}: ordinal not in range({})",
                            highest + 1
                        ),
                    ));
                }
            }
        }
        Ok(result)
    }

    pub fn decode(&self, bytes: &[u8], encoding: &str, errors: &str) -> Outcome<String> {
        let name = encoding.to_lowercase().replace('_', "-");
        match name.as_str() {
            "" | "utf-8" | "utf8" | "utf-8-sig" | "ascii" | "us-ascii" => {}
            "latin-1" | "iso-8859-1" | "latin1" => {
                return Ok(bytes.iter().map(|&byte| byte as char).collect());
            }
            "utf-16" | "utf-16-le" | "utf-16-be" => {
                let is_big =
                    name == "utf-16-be" || (name == "utf-16" && bytes.starts_with(&[0xFE, 0xFF]));
                let units = bytes.as_chunks::<2>().0.iter().map(|&pair| {
                    if is_big {
                        u16::from_be_bytes(pair)
                    } else {
                        u16::from_le_bytes(pair)
                    }
                });
                let text: String = char::decode_utf16(units)
                    .map(|letter| letter.unwrap_or('\u{FFFD}'))
                    .collect();
                return Ok(text.trim_start_matches('\u{FEFF}').into());
            }
            _ => return Err(self.error("LookupError", format!("unknown encoding: {encoding}"))),
        }
        let mut result = String::new();
        let mut rest = bytes;
        if name == "utf-8-sig" {
            rest = rest.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(rest);
        }
        loop {
            match core::str::from_utf8(rest) {
                Ok(text) => {
                    result.push_str(text);
                    return Ok(result);
                }
                Err(error) => {
                    let good = error.valid_up_to();
                    result.push_str(&String::from_utf8_lossy(&rest[..good]));
                    let count = error.error_len().unwrap_or(rest.len() - good);
                    match errors {
                        "ignore" => {}
                        "replace" => result.push('\u{FFFD}'),
                        "backslashreplace" => {
                            for byte in &rest[good..good + count] {
                                result.push_str(&format!("\\x{byte:02x}"));
                            }
                        }
                        _ => {
                            let place = bytes.len() - rest.len() + good;
                            let byte = rest[good];
                            let reason = if error.error_len().is_none() {
                                "unexpected end of data"
                            } else if (0xC2..0xF5).contains(&byte) {
                                "invalid continuation byte"
                            } else {
                                "invalid start byte"
                            };
                            return Err(self.error(
                                "UnicodeDecodeError",
                                format!(
                                    "'utf-8' codec can't decode byte {byte:#04x} in position {place}: {reason}"
                                ),
                            ));
                        }
                    }
                    rest = &rest[good + count..];
                }
            }
        }
    }
}

const METHODS: &[Entry] = &[
    ("upper", |m, g| {
        simple(m, g, "upper", |text| text.to_uppercase().into())
    }),
    ("lower", |m, g| {
        simple(m, g, "lower", |text| text.to_lowercase().into())
    }),
    ("casefold", |m, g| {
        simple(m, g, "casefold", |text| {
            text.to_lowercase().replace('ß', "ss").into()
        })
    }),
    ("capitalize", |m, g| {
        simple(m, g, "capitalize", |text| swap_first(text, false).into())
    }),
    ("title", |m, g| {
        simple(m, g, "title", |text| swap_first(text, true).into())
    }),
    ("swapcase", |m, g| {
        simple(m, g, "swapcase", |text| {
            let mut result = String::new();
            for letter in text.chars() {
                if letter.is_uppercase() {
                    result.extend(letter.to_lowercase());
                } else {
                    result.extend(letter.to_uppercase());
                }
            }
            result.into()
        })
    }),
    ("isalpha", |m, g| {
        simple(m, g, "isalpha", |text| all(text, char::is_alphabetic))
    }),
    ("isalnum", |m, g| {
        simple(m, g, "isalnum", |text| all(text, char::is_alphanumeric))
    }),
    ("isdigit", |m, g| {
        simple(m, g, "isdigit", |text| all(text, is_digit))
    }),
    ("isdecimal", |m, g| {
        simple(m, g, "isdecimal", |text| {
            all(text, |one| is_digit(one) && !is_raised(one))
        })
    }),
    ("isnumeric", |m, g| {
        simple(m, g, "isnumeric", |text| all(text, char::is_numeric))
    }),
    ("isspace", |m, g| {
        simple(m, g, "isspace", |text| all(text, is_space))
    }),
    ("isascii", |m, g| {
        simple(m, g, "isascii", |text| text.is_ascii().into())
    }),
    ("isprintable", |m, g| {
        simple(m, g, "isprintable", |text| {
            text.chars().all(show::is_visible).into()
        })
    }),
    ("isidentifier", |m, g| {
        simple(m, g, "isidentifier", |text| is_identifier(text).into())
    }),
    ("isupper", |m, g| {
        simple(m, g, "isupper", |text| {
            is_case(text, char::is_uppercase, char::is_lowercase)
        })
    }),
    ("islower", |m, g| {
        simple(m, g, "islower", |text| {
            is_case(text, char::is_lowercase, char::is_uppercase)
        })
    }),
    ("istitle", |m, g| {
        simple(m, g, "istitle", |text| is_title(text).into())
    }),
    ("find", |m, g| {
        Ok(find(m, g, "find", false)?.map_or(Value::Int(-1), Value::from))
    }),
    ("rfind", |m, g| {
        Ok(find(m, g, "rfind", true)?.map_or(Value::Int(-1), Value::from))
    }),
    ("index", |m, g| {
        found_or_error(m, find(m, g, "index", false)?)
    }),
    ("rindex", |m, g| {
        found_or_error(m, find(m, g, "rindex", true)?)
    }),
    ("count", |m, mut g| {
        let text = text(m, &mut g)?;
        let [wanted, start, end] = g.fixed(m, "count", ["sub", "start", "end"], 1)?;
        let wanted = text_of(m, &wanted)?;
        let Some((part, _)) = part(m, &text, &start, &end)? else {
            return Ok(Value::Int(0));
        };
        if wanted.count() == 0 {
            return Ok((part.chars().count() + 1).into());
        }
        Ok(part.matches(wanted.as_str()).count().into())
    }),
    ("startswith", |m, g| is_at_end(m, g, "startswith", true)),
    ("endswith", |m, g| is_at_end(m, g, "endswith", false)),
    ("strip", |m, g| strip(m, g, "strip", true, true)),
    ("lstrip", |m, g| strip(m, g, "lstrip", true, false)),
    ("rstrip", |m, g| strip(m, g, "rstrip", false, true)),
    ("split", |m, g| split(m, g, "split", false)),
    ("rsplit", |m, g| split(m, g, "rsplit", true)),
    ("splitlines", |m, mut g| {
        let text = text(m, &mut g)?;
        let [keep] = g.fixed(m, "splitlines", ["keepends"], 0)?;
        let lines = lines(text.as_str(), m.truth(&keep)?);
        Ok(Value::list(lines.into_iter().map(Value::from).collect()))
    }),
    ("partition", |m, g| partition(m, g, "partition", false)),
    ("rpartition", |m, g| partition(m, g, "rpartition", true)),
    ("center", |m, g| {
        pad(m, g, "center", |room, width| room / 2 + (room & width & 1))
    }),
    ("ljust", |m, g| pad(m, g, "ljust", |_, _| 0)),
    ("rjust", |m, g| pad(m, g, "rjust", |room, _| room)),
    ("zfill", |m, mut g| {
        let text = text(m, &mut g)?;
        let [width] = g.fixed(m, "zfill", ["width"], 1)?;
        let room = (m.index(&width)?.max(0) as usize).saturating_sub(text.count());
        let all = text.as_str();
        let sign = if all.starts_with(['+', '-']) { 1 } else { 0 };
        Ok(format!("{}{}{}", &all[..sign], "0".repeat(room), &all[sign..]).into())
    }),
    ("join", join),
    ("replace", replace),
    ("removeprefix", |m, mut g| {
        let text = text(m, &mut g)?;
        let [prefix] = g.fixed(m, "removeprefix", ["prefix"], 1)?;
        let prefix = text_of(m, &prefix)?;
        Ok(text
            .as_str()
            .strip_prefix(prefix.as_str())
            .unwrap_or(text.as_str())
            .into())
    }),
    ("removesuffix", |m, mut g| {
        let text = text(m, &mut g)?;
        let [suffix] = g.fixed(m, "removesuffix", ["suffix"], 1)?;
        let suffix = text_of(m, &suffix)?;
        Ok(text
            .as_str()
            .strip_suffix(suffix.as_str())
            .unwrap_or(text.as_str())
            .into())
    }),
    ("expandtabs", |m, mut g| {
        let text = text(m, &mut g)?;
        let [size] = g.fixed(m, "expandtabs", ["tabsize"], 0)?;
        let size = if size.is_missing() {
            8
        } else {
            m.index(&size)?.max(0) as usize
        };
        Ok(expand_tabs(text.as_str(), size).into())
    }),
    ("encode", |m, mut g| {
        let text = text(m, &mut g)?;
        let [encoding, errors] = g.fixed(m, "encode", ["encoding", "errors"], 0)?;
        let (encoding, errors) = (encoding_of(m, &encoding)?, encoding_of(m, &errors)?);
        Ok(Value::bytes(m.encode(text.as_str(), &encoding, &errors)?))
    }),
    ("format", |m, mut g| {
        let text = text(m, &mut g)?;
        Ok(m.format_text(text.as_str(), &g)?.into())
    }),
    ("format_map", |m, mut g| {
        let text = text(m, &mut g)?;
        let [mapping] = g.fixed(m, "format_map", ["mapping"], 1)?;
        let given = Given {
            list: vec![],
            named: m.names_of(&mapping.plain())?,
        };
        Ok(m.format_text(text.as_str(), &given)?.into())
    }),
    ("translate", translate),
];

fn is_raised(letter: char) -> bool {
    matches!(letter, '²' | '³' | '¹' | '\u{2070}'..='\u{2079}' | '\u{2080}'..='\u{2089}')
}

/// Digits of any alphabet. Rust has no list of them, but they come in rows of ten.
pub fn is_digit(letter: char) -> bool {
    letter.is_ascii_digit()
        || is_raised(letter)
        || (letter.is_numeric() && digit_of(letter).is_some())
}

/// What a digit of another alphabet stands for.
pub fn digit_of(letter: char) -> Option<u32> {
    const ROWS: &[u32] = &[
        0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
        0xE50, 0xED0, 0xF20, 0x1040, 0x17E0, 0x1810, 0xFF10,
    ];
    let code = letter as u32;
    ROWS.iter()
        .find(|&&row| (row..row + 10).contains(&code))
        .map(|row| code - row)
}

pub fn prepare(machine: &Machine) {
    let class = &machine.types.text;
    add(machine, class, Takes::Inner, METHODS);
    let function = Value::native("maketrans", make_table, Takes::Arguments);
    let wrapper = Value::Wrapper(Rc::new(Wrapper::Static(function)));
    class
        .fields
        .borrow_mut()
        .set_text(&machine.text("maketrans"), wrapper);
}

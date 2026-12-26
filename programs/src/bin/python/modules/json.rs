//! Reads and writes JSON.

use super::text;
use crate::running::machine::Machine;
use crate::values::dict::Dict;
use crate::values::types::Entry;
use crate::values::value::{Outcome, Takes, Value};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

struct Reader<'a> {
    machine: &'a Machine,
    text: &'a str,
    at: usize,
    /// Functions of the program, or `None`.
    object_hook: Value,
    pairs_hook: Value,
    parse_int: Value,
    parse_float: Value,
}

/// What is wrong, and where. The Python part turns that into its own exception.
fn problem(machine: &Machine, message: &str, at: usize) -> Value {
    let arguments = vec![message.into(), at.into()];
    machine.error_with("ValueError", arguments)
}

impl Reader<'_> {
    fn next(&self) -> u8 {
        self.text.as_bytes().get(self.at).copied().unwrap_or(0)
    }

    fn space(&mut self) {
        while matches!(self.next(), b' ' | b'\n' | b'\r' | b'\t') {
            self.at += 1;
        }
    }

    fn fail<T>(&self, message: &str, at: usize) -> Outcome<T> {
        Err(problem(
            self.machine,
            message,
            self.text[..at].chars().count(),
        ))
    }

    fn value(&mut self) -> Outcome {
        self.space();
        let start = self.at;
        match self.next() {
            b'"' => {
                self.at += 1;
                Ok(self.string()?.into())
            }
            b'{' => self.machine.deeper(|| self.object()),
            b'[' => self.machine.deeper(|| self.array()),
            b'-' | b'0'..=b'9' if self.text[start..].starts_with("-Infinity") => {
                self.at += 9;
                Ok(f64::NEG_INFINITY.into())
            }
            b'-' | b'0'..=b'9' => self.number(),
            _ => {
                let words = [
                    ("true", Value::Bool(true)),
                    ("false", Value::Bool(false)),
                    ("null", Value::None),
                    ("NaN", f64::NAN.into()),
                    ("Infinity", f64::INFINITY.into()),
                ];
                for (word, value) in words {
                    if self.text[start..].starts_with(word) {
                        self.at += word.len();
                        return Ok(value);
                    }
                }
                self.fail("Expecting value", start)
            }
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.at;
        while self.next().is_ascii_digit() {
            self.at += 1;
        }
        self.at - start
    }

    fn number(&mut self) -> Outcome {
        let start = self.at;
        self.at += usize::from(self.next() == b'-');
        if self.next() == b'0' {
            self.at += 1;
        } else if self.digits() == 0 {
            return self.fail("Expecting value", start);
        }
        let mut is_float = false;
        let mut end = self.at;
        if self.next() == b'.' {
            self.at += 1;
            if self.digits() > 0 {
                is_float = true;
                end = self.at;
            }
            self.at = end;
        }
        if matches!(self.next(), b'e' | b'E') {
            self.at += 1;
            self.at += usize::from(matches!(self.next(), b'+' | b'-'));
            if self.digits() > 0 {
                is_float = true;
                end = self.at;
            }
            self.at = end;
        }
        let digits = &self.text[start..end];
        let own = if is_float {
            &self.parse_float
        } else {
            &self.parse_int
        };
        if !own.is_none() {
            return self.machine.call_with(own, vec![digits.into()]);
        }
        Ok(if is_float {
            crate::values::floats::parse(digits)
                .unwrap_or(f64::NAN)
                .into()
        } else if let Ok(number) = digits.parse() {
            Value::Int(number)
        } else {
            let number = crate::values::big::Big::parse(digits.trim_start_matches('-'), 10);
            if digits.starts_with('-') {
                number.negative().into()
            } else {
                number.into()
            }
        })
    }

    /// The rest of a text, after the first quote.
    fn string(&mut self) -> Outcome<String> {
        let start = self.at - 1;
        let mut result = String::new();
        loop {
            let rest = &self.text[self.at..];
            let Some(length) = rest.find(|letter| matches!(letter, '"' | '\\' | '\0'..='\x1F'))
            else {
                return self.fail("Unterminated string starting at", start);
            };
            result.push_str(&rest[..length]);
            self.at += length;
            let at = self.at;
            let letter = self.next();
            self.at += 1;
            if letter == b'"' {
                return Ok(result);
            }
            if letter != b'\\' {
                return self.fail("Invalid control character at", at);
            }
            let letter = self.next();
            self.at += 1;
            result.push(match letter {
                b'n' => '\n',
                b't' => '\t',
                b'r' => '\r',
                b'b' => '\u{8}',
                b'f' => '\u{C}',
                b'"' | b'\\' | b'/' => char::from(letter),
                b'u' => {
                    let code = self.code(at)?;
                    let low = if (0xD800..0xDC00).contains(&code)
                        && self.text[self.at..].starts_with("\\u")
                    {
                        self.at += 2;
                        Some(self.code(at)?)
                    } else {
                        None
                    };
                    let code = match low {
                        Some(low @ 0xDC00..0xE000) => {
                            0x10000 + ((code - 0xD800) << 10) + low - 0xDC00
                        }
                        _ => code,
                    };
                    // Halves of a character cannot be in a text here.
                    char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
                }
                0 => return self.fail("Unterminated string starting at", start),
                _ => return self.fail("Invalid \\escape", at),
            });
        }
    }

    fn code(&mut self, at: usize) -> Outcome<u32> {
        let digits = self.text.get(self.at..self.at + 4);
        match digits.and_then(|digits| u32::from_str_radix(digits, 16).ok()) {
            Some(code) => {
                self.at += 4;
                Ok(code)
            }
            None => self.fail("Invalid \\uXXXX escape", at + 1),
        }
    }

    fn array(&mut self) -> Outcome {
        self.at += 1;
        let mut items = Vec::new();
        self.space();
        if self.next() == b']' {
            self.at += 1;
            return Ok(Value::list(items));
        }
        loop {
            items.push(self.value()?);
            self.space();
            match self.next() {
                b']' => {
                    self.at += 1;
                    return Ok(Value::list(items));
                }
                b',' => {
                    let comma = self.at;
                    self.at += 1;
                    self.space();
                    if self.next() == b']' {
                        return self.fail("Illegal trailing comma before end of array", comma);
                    }
                }
                _ => return self.fail("Expecting ',' delimiter", self.at),
            }
        }
    }

    fn object(&mut self) -> Outcome {
        self.at += 1;
        let mut pairs = Vec::new();
        self.space();
        if self.next() == b'}' {
            self.at += 1;
        } else {
            loop {
                self.space();
                if self.next() != b'"' {
                    let message = "Expecting property name enclosed in double quotes";
                    return self.fail(message, self.at);
                }
                self.at += 1;
                // The same names come again and again in a list of objects.
                let name = self.string()?;
                let name = if name.len() < 32 {
                    self.machine.text(&name)
                } else {
                    alloc::rc::Rc::new(name.into())
                };
                self.space();
                if self.next() != b':' {
                    return self.fail("Expecting ':' delimiter", self.at);
                }
                self.at += 1;
                pairs.push((name, self.value()?));
                self.space();
                let comma = self.at;
                self.at += 1;
                match self.text.as_bytes().get(comma) {
                    Some(b'}') => break,
                    Some(b',') => {
                        self.space();
                        if self.next() == b'}' {
                            let message = "Illegal trailing comma before end of object";
                            return self.fail(message, comma);
                        }
                    }
                    _ => return self.fail("Expecting ',' delimiter", comma),
                }
            }
        }
        if !self.pairs_hook.is_none() {
            let pairs = pairs
                .into_iter()
                .map(|(name, value)| Value::tuple(vec![Value::Text(name), value]));
            return self
                .machine
                .call_with(&self.pairs_hook, vec![Value::list(pairs.collect())]);
        }
        let mut object = Dict::new();
        for (name, value) in pairs {
            object.set_text(&name, value);
        }
        let object = Value::dict(object);
        if self.object_hook.is_none() {
            return Ok(object);
        }
        self.machine.call_with(&self.object_hook, vec![object])
    }
}

struct Writer<'a> {
    machine: &'a Machine,
    result: String,
    /// What each step moves in, or nothing for everything on one line.
    indent: Option<String>,
    between: String,
    after_name: String,
    is_ascii: bool,
    is_sorted: bool,
    skips_keys: bool,
    allows_nan: bool,
    default: Value,
    /// Everything around the place, to find things that are inside of themselves.
    around: Vec<usize>,
}

fn quoted(text: &str, is_ascii: bool, result: &mut String) {
    result.push('"');
    for letter in text.chars() {
        match letter {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            '\u{8}' => result.push_str("\\b"),
            '\u{C}' => result.push_str("\\f"),
            '\0'..='\x1F' => result.push_str(&format!("\\u{:04x}", letter as u32)),
            '\x7F'.. if is_ascii && letter != '\x7F' => {
                for half in letter.encode_utf16(&mut [0; 2]) {
                    result.push_str(&format!("\\u{half:04x}"));
                }
            }
            letter => result.push(letter),
        }
    }
    result.push('"');
}

impl Writer<'_> {
    fn line(&mut self) {
        if let Some(indent) = &self.indent {
            self.result.push('\n');
            let count = self.around.len();
            (0..count).for_each(|_| self.result.push_str(indent));
        }
    }

    fn float(&self, number: f64) -> Outcome<String> {
        if number.is_finite() {
            return Ok(crate::values::floats::show(number));
        }
        if !self.allows_nan {
            let number = crate::values::floats::show(number);
            let message = format!("Out of range float values are not JSON compliant: {number}");
            return Err(self.machine.value_error(message));
        }
        Ok(if number.is_nan() {
            "NaN"
        } else if number > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        }
        .into())
    }

    fn enter(&mut self, value: &Value) -> Outcome<()> {
        let address = value.address().unwrap_or(0);
        if self.around.contains(&address) {
            return Err(self.machine.value_error("Circular reference detected"));
        }
        self.around.push(address);
        Ok(())
    }

    fn value(&mut self, value: &Value) -> Outcome<()> {
        match value.plain() {
            Value::None => self.result.push_str("null"),
            Value::Bool(true) => self.result.push_str("true"),
            Value::Bool(false) => self.result.push_str("false"),
            Value::Int(number) => self.result.push_str(&format!("{number}")),
            Value::Big(number) => self.result.push_str(&number.text(10)),
            Value::Float(number) => {
                let number = self.float(number)?;
                self.result.push_str(&number);
            }
            Value::Text(text) => quoted(text.as_str(), self.is_ascii, &mut self.result),
            Value::List(_) | Value::Tuple(_) => {
                let items = self.machine.collect(value)?;
                if items.is_empty() {
                    self.result.push_str("[]");
                    return Ok(());
                }
                self.enter(value)?;
                self.result.push('[');
                for (place, item) in items.iter().enumerate() {
                    if place > 0 {
                        self.result.push_str(&self.between);
                    }
                    self.line();
                    self.machine.deeper(|| self.value(item))?;
                }
                self.around.pop();
                self.line();
                self.result.push(']');
            }
            Value::Dict(dict) => {
                let mut items: Vec<(Value, Value)> = {
                    let dict = dict.borrow();
                    dict.iter()
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect()
                };
                if items.is_empty() {
                    self.result.push_str("{}");
                    return Ok(());
                }
                if self.is_sorted {
                    let pairs = items
                        .into_iter()
                        .map(|(key, value)| Value::tuple(vec![key, value]));
                    let first = Value::native(
                        "first",
                        |m, g| m.item(&g.list[0], &Value::Int(0)),
                        Takes::Arguments,
                    );
                    let sorted = self.machine.sort(pairs.collect(), &first, false)?;
                    items = sorted
                        .into_iter()
                        .filter_map(|pair| match pair {
                            Value::Tuple(pair) => Some((pair[0].clone(), pair[1].clone())),
                            _ => None,
                        })
                        .collect();
                }
                self.enter(value)?;
                self.result.push('{');
                let mut is_first = true;
                for (key, item) in &items {
                    let name = match key.plain() {
                        Value::Text(text) => String::from(text.as_str()),
                        Value::Bool(value) => format!("{value}"),
                        Value::None => "null".into(),
                        Value::Float(number) => self.float(number)?,
                        Value::Int(number) => format!("{number}"),
                        Value::Big(number) => number.text(10),
                        _ if self.skips_keys => continue,
                        _ => {
                            let name = self.machine.type_name(key);
                            return Err(self.machine.type_error(format!(
                                "keys must be str, int, float, bool or None, not {name}"
                            )));
                        }
                    };
                    if !is_first {
                        self.result.push_str(&self.between);
                    }
                    is_first = false;
                    self.line();
                    quoted(&name, self.is_ascii, &mut self.result);
                    self.result.push_str(&self.after_name);
                    self.machine.deeper(|| self.value(item))?;
                }
                self.around.pop();
                self.line();
                self.result.push('}');
            }
            _ if !self.default.is_none() => {
                self.enter(value)?;
                let other = self.machine.call_with(&self.default, vec![value.clone()])?;
                // It does not move anything in.
                self.around.pop();
                self.machine.deeper(|| self.value(&other))?;
            }
            _ => {
                let name = self.machine.type_name(value);
                let message = format!("Object of type {name} is not JSON serializable");
                return Err(self.machine.type_error(message));
            }
        }
        Ok(())
    }
}

pub const FUNCTIONS: &[Entry] = &[
    // Returns the value, and where it ends.
    ("read", |m, g| {
        let names = [
            "text",
            "start",
            "object_hook",
            "pairs_hook",
            "parse_int",
            "parse_float",
        ];
        let [
            source,
            start,
            object_hook,
            pairs_hook,
            parse_int,
            parse_float,
        ] = g.fixed(m, "read", names, 6)?;
        let source = text(m, &source)?;
        let mut reader = Reader {
            machine: m,
            text: &source,
            at: m.index(&start)? as usize,
            object_hook,
            pairs_hook,
            parse_int,
            parse_float,
        };
        let value = reader.value()?;
        reader.space();
        let end = source[..reader.at].chars().count();
        Ok(Value::tuple(vec![
            value,
            end.into(),
            (reader.at == source.len()).into(),
        ]))
    }),
    ("write", |m, g| {
        let names = [
            "value",
            "indent",
            "between",
            "after_name",
            "is_ascii",
            "is_sorted",
            "skips_keys",
            "allows_nan",
            "default",
        ];
        let [
            value,
            indent,
            between,
            after_name,
            is_ascii,
            is_sorted,
            skips_keys,
            allows_nan,
            default,
        ] = g.fixed(m, "write", names, 9)?;
        let mut writer = Writer {
            machine: m,
            result: String::new(),
            indent: if indent.is_none() {
                None
            } else {
                Some(text(m, &indent)?)
            },
            between: text(m, &between)?,
            after_name: text(m, &after_name)?,
            is_ascii: m.truth(&is_ascii)?,
            is_sorted: m.truth(&is_sorted)?,
            skips_keys: m.truth(&skips_keys)?,
            allows_nan: m.truth(&allows_nan)?,
            default,
            around: Vec::new(),
        };
        writer.value(&value)?;
        Ok(writer.result.into())
    }),
];

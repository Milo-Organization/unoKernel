//! Text with values in it: `format`, `str.format` and `%`.

use super::big::Big;
use super::floats;
use super::value::{Given, Outcome, Value};
use crate::running::machine::Machine;
use crate::running::operate::Number;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// What comes after the colon in `{value:>10.2f}`.
#[derive(Default)]
struct Layout {
    fill: Option<char>,
    align: Option<char>,
    sign: Option<char>,
    is_alternate: bool,
    width: usize,
    /// `,` or `_` between groups of digits.
    group: Option<char>,
    precision: Option<usize>,
    kind: Option<char>,
}

impl Layout {
    fn parse(text: &str) -> Option<Self> {
        let mut layout = Self::default();
        let letters: Vec<char> = text.chars().collect();
        let mut at = 0;
        let is_align = |place: usize| {
            letters
                .get(place)
                .copied()
                .filter(|letter| matches!(letter, '<' | '>' | '=' | '^'))
        };
        if let Some(align) = is_align(1) {
            layout.fill = letters.first().copied();
            layout.align = Some(align);
            at = 2;
        } else if let Some(align) = is_align(0) {
            layout.align = Some(align);
            at = 1;
        }
        if let Some(&sign @ ('+' | '-' | ' ')) = letters.get(at) {
            layout.sign = Some(sign);
            at += 1;
        }
        if letters.get(at) == Some(&'z') {
            at += 1;
        }
        if letters.get(at) == Some(&'#') {
            layout.is_alternate = true;
            at += 1;
        }
        if letters.get(at) == Some(&'0') {
            if layout.align.is_none() {
                layout.align = Some('=');
            }
            layout.fill = layout.fill.or(Some('0'));
            at += 1;
        }
        let number = |at: &mut usize| {
            let mut number: Option<usize> = None;
            while let Some(digit) = letters.get(*at).and_then(|letter| letter.to_digit(10)) {
                number = Some(
                    number
                        .unwrap_or(0)
                        .saturating_mul(10)
                        .saturating_add(digit as usize),
                );
                *at += 1;
            }
            number
        };
        layout.width = number(&mut at).unwrap_or(0).min(1 << 24);
        if let Some(&group @ (',' | '_')) = letters.get(at) {
            layout.group = Some(group);
            at += 1;
        }
        if letters.get(at) == Some(&'.') {
            at += 1;
            layout.precision = Some(number(&mut at)?.min(1 << 20));
        }
        layout.kind = letters.get(at).copied();
        (at + usize::from(layout.kind.is_some()) == letters.len()).then_some(layout)
    }

    fn sign_of(&self, is_negative: bool) -> &'static str {
        match self.sign {
            _ if is_negative => "-",
            Some('+') => "+",
            Some(' ') => " ",
            _ => "",
        }
    }

    /// Puts something around the text until it is wide enough.
    fn place(&self, sign: &str, body: &str, usual: char) -> String {
        let length = sign.chars().count() + body.chars().count();
        let missing = self.width.saturating_sub(length);
        let fill = self.fill.unwrap_or(' ');
        let add = |count: usize| -> String { core::iter::repeat_n(fill, count).collect() };
        match self.align.unwrap_or(usual) {
            '<' => format!("{sign}{body}{}", add(missing)),
            '^' => {
                let left = missing / 2;
                format!("{}{sign}{body}{}", add(left), add(missing - left))
            }
            '=' => format!("{sign}{}{body}", add(missing)),
            _ => format!("{}{sign}{body}", add(missing)),
        }
    }

    /// The same for numbers, which can have groups of digits.
    fn place_number(&self, sign: &str, digits: &str, rest: &str, size: usize) -> String {
        let Some(group) = self.group else {
            return self.place(sign, &format!("{digits}{rest}"), '>');
        };
        let mut digits = String::from(digits);
        if self.fill == Some('0') && self.align == Some('=') {
            // The zeros in front are in groups as well.
            let room = self.width.saturating_sub(sign.len() + rest.len());
            while grouped_length(digits.len() + 1, size) <= room
                || (grouped_length(digits.len(), size) < room)
            {
                digits.insert(0, '0');
            }
        }
        self.place(
            sign,
            &format!("{}{rest}", grouped(&digits, group, size)),
            '>',
        )
    }
}

fn grouped_length(count: usize, size: usize) -> usize {
    count + count.saturating_sub(1) / size
}

fn grouped(digits: &str, group: char, size: usize) -> String {
    let mut result = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(size) {
            result.push(group);
        }
        result.push(digit);
    }
    result
}

impl Machine {
    /// Like `format()`.
    pub fn format(&self, value: &Value, format: &str) -> Outcome<String> {
        if let Some(text) = self.call_own(value, &self.names.format, vec![format.into()])? {
            return match text.as_text() {
                Some(text) => Ok(text.as_str().into()),
                None => Err(self.type_error("__format__ must return a str")),
            };
        }
        if format.is_empty() {
            return self.string(value);
        }
        self.plain_format(value, format)
    }

    pub fn plain_format(&self, value: &Value, format: &str) -> Outcome<String> {
        let plain = value.plain();
        let layout = Layout::parse(format).ok_or_else(|| {
            let name = self.type_name(value);
            let message =
                format!("Invalid format specifier '{format}' for object of type '{name}'");
            self.value_error(message)
        })?;
        match &plain {
            Value::Text(text) => {
                if let Some(kind) = layout.kind.filter(|kind| *kind != 's') {
                    return Err(self.no_kind(kind, value));
                }
                if layout.sign.is_some() {
                    let message = "Sign not allowed in string format specifier";
                    return Err(self.value_error(message));
                }
                if layout.align == Some('=') && layout.fill != Some('0') {
                    let message = "'=' alignment not allowed in string format specifier";
                    return Err(self.value_error(message));
                }
                let text = match layout.precision {
                    Some(count) => text.part(0, count),
                    None => text.as_str(),
                };
                let align = if layout.align == Some('=') {
                    Some('<')
                } else {
                    layout.align
                };
                Ok(Layout { align, ..layout }.place("", text, '<'))
            }
            Value::Float(number) => self.format_float(value, *number, &layout),
            Value::Int(_) | Value::Big(_) | Value::Bool(_) => match layout.kind {
                Some('e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%') => {
                    let number = self.float(&plain)?;
                    self.format_float(value, number, &layout)
                }
                _ => self.format_whole(value, &self.big(&plain)?, &layout),
            },
            _ => {
                let name = self.type_name(value);
                let message = format!("unsupported format string passed to {name}.__format__");
                Err(self.type_error(message))
            }
        }
    }

    fn no_kind(&self, kind: char, value: &Value) -> Value {
        let name = self.type_name(value);
        self.value_error(format!(
            "Unknown format code '{kind}' for object of type '{name}'"
        ))
    }

    fn format_whole(&self, value: &Value, number: &Big, layout: &Layout) -> Outcome<String> {
        if layout.precision.is_some() {
            let message = "Precision not allowed in integer format specifier";
            return Err(self.value_error(message));
        }
        let kind = layout.kind.unwrap_or('d');
        let (base, start) = match kind {
            'd' | 'n' => (10, ""),
            'b' => (2, "0b"),
            'o' => (8, "0o"),
            'x' => (16, "0x"),
            'X' => (16, "0X"),
            'c' => {
                let letter = number.small().and_then(|code| char::from_u32(code as u32));
                let Some(letter) = letter else {
                    let message = "%c arg not in range(0x110000)";
                    return Err(self.error("OverflowError", message));
                };
                let mut buffer = [0; 4];
                return Ok(layout.place("", letter.encode_utf8(&mut buffer), '<'));
            }
            _ => return Err(self.no_kind(kind, value)),
        };
        let mut digits = number.absolute().text(base);
        if kind == 'X' {
            digits = digits.to_uppercase();
        }
        let start = if layout.is_alternate { start } else { "" };
        let sign = format!("{}{start}", layout.sign_of(number.is_negative()));
        let size = if base == 10 { 3 } else { 4 };
        Ok(layout.place_number(&sign, &digits, "", size))
    }

    fn format_float(&self, value: &Value, number: f64, layout: &Layout) -> Outcome<String> {
        let text = match (layout.kind, layout.precision) {
            (None, None) => floats::show(number.abs()),
            (None, Some(precision)) => floats::format_short(number, precision),
            (Some(kind @ ('e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%')), precision) => {
                floats::format(number, kind, precision.unwrap_or(6), layout.is_alternate)
            }
            (Some('n'), precision) => {
                floats::format(number, 'g', precision.unwrap_or(6), layout.is_alternate)
            }
            (Some(kind), _) => return Err(self.no_kind(kind, value)),
        };
        let is_digit = |letter: char| letter.is_ascii_digit();
        let end = text.find(|letter| !is_digit(letter)).unwrap_or(text.len());
        let is_negative = number.is_sign_negative() && !number.is_nan();
        let sign = layout.sign_of(is_negative);
        Ok(layout.place_number(sign, &text[..end], &text[end..], 3))
    }

    /// Like `str.format`.
    pub fn format_text(&self, text: &str, given: &Given) -> Outcome<String> {
        let mut next = Numbering::default();
        self.format_fields(text, given, &mut next, 2)
    }

    fn format_fields(
        &self,
        text: &str,
        given: &Given,
        next: &mut Numbering,
        depth: usize,
    ) -> Outcome<String> {
        if depth == 0 {
            return Err(self.value_error("Max string recursion exceeded"));
        }
        let mut result = String::new();
        let mut rest = text;
        while let Some(at) = rest.find(['{', '}']) {
            result.push_str(&rest[..at]);
            let sign = &rest[at..=at];
            rest = &rest[at + 1..];
            if rest.starts_with(sign) {
                result.push_str(sign);
                rest = &rest[1..];
                continue;
            }
            if sign == "}" {
                return Err(self.value_error("Single '}' encountered in format string"));
            }
            // The end of the field. Others can be in its format.
            let mut open = 1;
            let end = rest.char_indices().find(|(_, letter)| {
                match letter {
                    '{' => open += 1,
                    '}' => open -= 1,
                    _ => {}
                }
                open == 0
            });
            let Some((end, _)) = end else {
                let message = if rest.is_empty() {
                    "Single '{' encountered in format string"
                } else {
                    "expected '}' before end of string"
                };
                return Err(self.value_error(message));
            };
            let field = &rest[..end];
            rest = &rest[end + 1..];
            let (name, format) = field.split_once(':').unwrap_or((field, ""));
            let (name, conversion) = match name.split_once('!') {
                Some((name, conversion)) => (name, Some(conversion)),
                None => (name, None),
            };
            let value = self.field(name, given, next)?;
            let format = self.format_fields(format, given, next, depth - 1)?;
            let value = match conversion {
                None => value,
                Some("r") => self.show(&value)?.into(),
                Some("s") => self.string(&value)?.into(),
                Some("a") => super::show::only_ascii(&self.show(&value)?).into(),
                Some(other) => {
                    let message = format!("Unknown conversion specifier {other}");
                    return Err(self.value_error(message));
                }
            };
            result.push_str(&self.format(&value, &format)?);
        }
        result.push_str(rest);
        Ok(result)
    }

    /// Finds the value for a field, like `0`, `name`, `one.part` or `one[key]`.
    fn field(&self, name: &str, given: &Given, next: &mut Numbering) -> Outcome {
        let end = name.find(['.', '[']).unwrap_or(name.len());
        let (first, mut rest) = name.split_at(end);
        let mut value = if first.is_empty() || first.bytes().all(|byte| byte.is_ascii_digit()) {
            let place = match first.parse::<usize>() {
                Ok(place) => {
                    if next.is_automatic == Some(true) {
                        return Err(self.value_error(
                            "cannot switch from automatic field numbering to manual field specification",
                        ));
                    }
                    next.is_automatic = Some(false);
                    place
                }
                Err(_) => {
                    if next.is_automatic == Some(false) {
                        return Err(self.value_error(
                            "cannot switch from manual field specification to automatic field numbering",
                        ));
                    }
                    next.is_automatic = Some(true);
                    next.number += 1;
                    next.number - 1
                }
            };
            given.list.get(place).cloned().ok_or_else(|| {
                let message =
                    format!("Replacement index {place} out of range for positional args tuple");
                self.error("IndexError", message)
            })?
        } else {
            let found = given.named.iter().find(|(name, _)| name.as_str() == first);
            match found {
                Some((_, value)) => value.clone(),
                None => return Err(self.error_with("KeyError", vec![first.into()])),
            }
        };
        while !rest.is_empty() {
            if let Some(after) = rest.strip_prefix('.') {
                let end = after.find(['.', '[']).unwrap_or(after.len());
                value = self.attribute(&value, &self.text(&after[..end]))?;
                rest = &after[end..];
            } else if let Some((key, after)) = rest
                .strip_prefix('[')
                .and_then(|after| after.split_once(']'))
            {
                let key = match key.parse::<i64>() {
                    Ok(number) => Value::Int(number),
                    Err(_) => key.into(),
                };
                value = self.item(&value, &key)?;
                rest = after;
            } else {
                return Err(
                    self.value_error("Only '.' or '[' may follow ']' in format field specifier")
                );
            }
        }
        Ok(value)
    }

    /// The older way, like `"%d%%" % 5`.
    /// The same for bytes. Letters stand for bytes in between.
    pub fn old_format_bytes(&self, format: &[u8], values: &Value) -> Outcome {
        let letters = |bytes: &[u8]| {
            bytes
                .iter()
                .map(|&byte| char::from(byte))
                .collect::<String>()
        };
        let change = |value: &Value| match value {
            Value::Bytes(bytes) => letters(bytes).into(),
            value => value.clone(),
        };
        let values = match values {
            Value::Tuple(all) => Value::tuple(all.iter().map(change).collect()),
            value => change(value),
        };
        let format = letters(format).replace("%b", "%s");
        let result = self.old_format(&format, &values)?;
        Ok(Value::bytes(
            result.chars().map(|letter| letter as u8).collect(),
        ))
    }

    pub fn old_format(&self, text: &str, values: &Value) -> Outcome<String> {
        let all = match values {
            Value::Tuple(all) => all.to_vec(),
            _ => vec![values.clone()],
        };
        let total = all.len();
        let mut all = all.into_iter();
        let mut used = 0;
        let mut result = String::new();
        let mut rest = text;
        let mut has_names = false;
        let mut next = |machine: &Self| {
            used += 1;
            all.next().ok_or_else(|| {
                let message = format!("not enough arguments for format string (got {total})");
                machine.type_error(message)
            })
        };
        while let Some(at) = rest.find('%') {
            result.push_str(&rest[..at]);
            let position = text.len() - rest.len() + at;
            rest = &rest[at + 1..];
            let mut named = None;
            if let Some(after) = rest.strip_prefix('(') {
                let Some((name, after)) = after.split_once(')') else {
                    return Err(self.value_error("incomplete format key"));
                };
                if !matches!(values.plain(), Value::Dict(_)) {
                    return Err(self.type_error("format requires a mapping"));
                }
                named = Some(self.item(values, &name.into())?);
                has_names = true;
                rest = after;
            }
            let mut layout = Layout {
                align: Some('>'),
                ..Layout::default()
            };
            let mut letters = rest.chars();
            let mut letter = letters.next();
            while let Some(flag @ ('-' | '+' | ' ' | '#' | '0')) = letter {
                match flag {
                    '-' => layout.align = Some('<'),
                    '#' => layout.is_alternate = true,
                    '0' => layout.fill = Some('0'),
                    _ if layout.sign == Some('+') => {}
                    _ => layout.sign = Some(flag),
                }
                letter = letters.next();
            }
            let mut number = |letter: &mut Option<char>, letters: &mut core::str::Chars| {
                if *letter == Some('*') {
                    *letter = letters.next();
                    return self.index(&next(self)?).map(Some);
                }
                let mut number = None;
                while let Some(digit) = letter.and_then(|letter| letter.to_digit(10)) {
                    number = Some(number.unwrap_or(0) * 10 + i64::from(digit));
                    *letter = letters.next();
                }
                Ok(number)
            };
            let width = number(&mut letter, &mut letters)?.unwrap_or(0);
            if width < 0 {
                layout.align = Some('<');
            }
            layout.width = width.unsigned_abs().min(1 << 24) as usize;
            if letter == Some('.') {
                letter = letters.next();
                let precision = number(&mut letter, &mut letters)?.unwrap_or(0);
                layout.precision = Some(precision.clamp(0, 1 << 20) as usize);
            }
            while let Some('l' | 'h' | 'L') = letter {
                letter = letters.next();
            }
            let Some(kind) = letter else {
                return Err(self.value_error("incomplete format"));
            };
            rest = letters.as_str();
            if kind == '%' {
                result.push('%');
                continue;
            }
            let value = match named {
                Some(value) => value,
                None => next(self)?,
            };
            if layout.fill == Some('0') && layout.align == Some('<') {
                layout.fill = None;
            }
            let text = match kind {
                's' | 'r' | 'a' => {
                    let text = match kind {
                        's' => self.string(&value)?,
                        'r' => self.show(&value)?,
                        _ => super::show::only_ascii(&self.show(&value)?),
                    };
                    let count = layout.precision.unwrap_or(usize::MAX);
                    let text: String = text.chars().take(count).collect();
                    layout.fill = None;
                    layout.place("", &text, '>')
                }
                'c' => {
                    layout.fill = None;
                    match value.as_text() {
                        Some(text) if text.count() == 1 => layout.place("", text.as_str(), '>'),
                        _ => {
                            layout.kind = Some('c');
                            layout.precision = None;
                            self.format_whole(&value, &self.big(&value)?, &layout)?
                        }
                    }
                }
                'd' | 'i' | 'u' | 'x' | 'X' | 'o' => {
                    let whole = match value.number() {
                        Some(Number::Float(number)) if matches!(kind, 'd' | 'i' | 'u') => {
                            Big::from_float(number)
                        }
                        Some(Number::Float(_)) | None => {
                            let name = self.type_name(&value);
                            let wanted = if matches!(kind, 'd' | 'i' | 'u') {
                                "a real number"
                            } else {
                                "an integer"
                            };
                            return Err(self.type_error(format!(
                                "format argument: %{kind} requires {wanted}, not {name}"
                            )));
                        }
                        Some(_) => self.big(&value)?,
                    };
                    if let Some(count) = layout.precision.take() {
                        // At least so many digits.
                        let digits = whole.absolute().text(if kind == 'o' { 8 } else { 10 });
                        let zeros = "0".repeat(count.saturating_sub(digits.len()));
                        let sign = layout.sign_of(whole.is_negative());
                        layout.fill = None;
                        layout.place(sign, &format!("{zeros}{digits}"), '>')
                    } else {
                        if layout.fill == Some('0') {
                            layout.align = Some('=');
                        }
                        layout.kind = Some(if matches!(kind, 'i' | 'u') { 'd' } else { kind });
                        self.format_whole(&value, &whole, &layout)?
                    }
                }
                'e' | 'E' | 'f' | 'F' | 'g' | 'G' => {
                    if layout.fill == Some('0') {
                        layout.align = Some('=');
                    }
                    layout.kind = Some(kind);
                    let number = self.float(&value)?;
                    self.format_float(&value, number, &layout)?
                }
                _ => {
                    let message = format!("unsupported format %{kind} at position {position}");
                    return Err(self.value_error(message));
                }
            };
            result.push_str(&text);
        }
        result.push_str(rest);
        let is_mapping = has_names || matches!(values, Value::Dict(_));
        if used < total && !is_mapping {
            return Err(self.type_error(format!(
                "not all arguments converted during string formatting (required {used}, got {total})"
            )));
        }
        Ok(result)
    }
}

#[derive(Default)]
struct Numbering {
    number: usize,
    is_automatic: Option<bool>,
}

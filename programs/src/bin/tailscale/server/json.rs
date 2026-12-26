//! JSON, the text format of all messages from and to the control server.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{self, Display, Write};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Json {
    #[default]
    Null,
    Bool(bool),
    /// Numbers stay as they were written.
    Number(String),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

static NULL: Json = Json::Null;

impl Json {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let mut reader = Reader {
            rest: str::from_utf8(data).ok()?,
        };
        let value = reader.value(0)?;
        reader.rest.trim_start().is_empty().then_some(value)
    }

    /// What an object has under a name, or `Null`.
    pub fn get(&self, name: &str) -> &Self {
        let mut fields = self.fields().iter();
        let field = fields.find(|(other, _)| other == name);
        field.map_or(&NULL, |(_, value)| value)
    }

    pub fn is_null(&self) -> bool {
        *self == Self::Null
    }

    pub fn fields(&self) -> &[(String, Self)] {
        match self {
            Self::Object(fields) => fields,
            _ => &[],
        }
    }

    pub fn list(&self) -> &[Self] {
        match self {
            Self::List(list) => list,
            _ => &[],
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            _ => "",
        }
    }

    pub fn bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<i64> {
        match self {
            Self::Number(text) => text.parse().ok(),
            _ => None,
        }
    }
}

struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<char> {
        let mut characters = self.rest.chars();
        let next = characters.next();
        self.rest = characters.as_str();
        next
    }

    fn take(&mut self, start: &str) -> bool {
        self.rest = self.rest.trim_start();
        let rest = self.rest.strip_prefix(start);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > 64 {
            return None;
        }
        for (word, value) in [
            ("null", Json::Null),
            ("true", Json::Bool(true)),
            ("false", Json::Bool(false)),
        ] {
            if self.take(word) {
                return Some(value);
            }
        }
        if self.take("[") {
            let mut list = Vec::new();
            while !self.take("]") {
                if !list.is_empty() && !self.take(",") {
                    return None;
                }
                list.push(self.value(depth + 1)?);
            }
            return Some(Json::List(list));
        }
        if self.take("{") {
            let mut fields = Vec::new();
            while !self.take("}") {
                if !fields.is_empty() && !self.take(",") {
                    return None;
                }
                let name = self.take("\"").then(|| self.text())??;
                let value = self.take(":").then(|| self.value(depth + 1))??;
                fields.push((name, value));
            }
            return Some(Json::Object(fields));
        }
        if self.take("\"") {
            return self.text().map(Json::Text);
        }
        let is_part = |c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E');
        let end = self.rest.find(|c| !is_part(c)).unwrap_or(self.rest.len());
        let (number, rest) = self.rest.split_at(end);
        self.rest = rest;
        (!number.is_empty()).then(|| Json::Number(number.into()))
    }

    /// The rest of a text, after the first quote.
    fn text(&mut self) -> Option<String> {
        let mut text = String::new();
        loop {
            text.push(match self.next()? {
                '"' => return Some(text),
                '\\' => match self.next()? {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    'b' => '\x08',
                    'f' => '\x0C',
                    'u' => {
                        let first = self.unit()?;
                        if (0xD800..0xDC00).contains(&first) {
                            // Two of these stand for one character.
                            let is_pair = self.next() == Some('\\') && self.next() == Some('u');
                            let pair = [first, is_pair.then(|| self.unit())??];
                            char::decode_utf16(pair).next()?.ok()?
                        } else {
                            char::from_u32(first.into())?
                        }
                    }
                    other => other,
                },
                other => other,
            });
        }
    }

    fn unit(&mut self) -> Option<u16> {
        let (digits, rest) = self.rest.split_at_checked(4)?;
        self.rest = rest;
        u16::from_str_radix(digits, 16).ok()
    }
}

/// Text with quotes around it, the way JSON wants it.
pub struct Quoted<'a>(pub &'a str);

impl Display for Quoted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_char('"')?;
        for character in self.0.chars() {
            match character {
                '"' | '\\' => write!(f, "\\{character}")?,
                '\0'..='\x1F' => write!(f, "\\u{:04x}", u32::from(character))?,
                _ => f.write_char(character)?,
            }
        }
        f.write_char('"')
    }
}

pub fn self_test() {
    let text =
        br#" {"a": [1, -2.5e3, true, null], "b": {"c": "x\n\"\u00e9\ud83d\ude00"}, "d": []} "#;
    let json = Json::parse(text).expect("it is fine");
    assert_eq!(json.get("a").list().len(), 4);
    assert_eq!(json.get("a").list()[0].number(), Some(1));
    assert_eq!(json.get("b").get("c").text(), "x\n\"\u{E9}\u{1F600}");
    assert!(json.get("d").list().is_empty() && json.get("e").get("f").is_null());
    for wrong in [
        "",
        "[1",
        "[1 2]",
        "{\"a\"}",
        "\"a",
        "1 2",
        "{\"a\":\"\\ud83d\"}",
    ] {
        assert_eq!(Json::parse(wrong.as_bytes()), None, "{wrong}");
    }
    let quoted = alloc::format!("{}", Quoted("a\"\\\n"));
    assert_eq!(quoted, r#""a\"\\\u000a""#);
}

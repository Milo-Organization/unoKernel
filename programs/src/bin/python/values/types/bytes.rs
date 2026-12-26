//! Bytes, for files and everything that is no text.

use super::{Entry, add, add_for_class};
use crate::running::machine::Machine;
use crate::values::value::{Class, Given, Outcome, Takes, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

pub fn bytes_of(machine: &Machine, value: &Value) -> Outcome<Vec<u8>> {
    match value.plain() {
        Value::Bytes(bytes) => Ok(bytes.to_vec()),
        Value::Text(_) => Err(machine.type_error("a bytes-like object is required, not 'str'")),
        value => {
            let mut bytes = Vec::new();
            for one in machine.collect(&value)? {
                match u8::try_from(machine.index(&one)?) {
                    Ok(byte) => bytes.push(byte),
                    Err(_) => return Err(machine.value_error("bytes must be in range(0, 256)")),
                }
            }
            Ok(bytes)
        }
    }
}

pub fn make(machine: &Machine, class: &Rc<Class>, given: Given) -> Outcome {
    let [value, encoding, errors] =
        given.fixed(machine, "bytes", ["source", "encoding", "errors"], 0)?;
    let bytes = match value.plain() {
        Value::Missing => Vec::new(),
        Value::Text(text) => {
            let Some(encoding) = encoding.as_text() else {
                return Err(machine.type_error("string argument without an encoding"));
            };
            let errors = errors.as_text();
            let errors = errors.as_ref().map_or("", |errors| errors.as_str());
            machine.encode(text.as_str(), encoding.as_str(), errors)?
        }
        Value::Int(count) if count < 0 => return Err(machine.value_error("negative count")),
        Value::Int(count) => vec![0; count as usize],
        _ => match machine.call_own(&value, &machine.names.bytes, vec![])? {
            Some(bytes) => bytes_of(machine, &bytes)?,
            None => bytes_of(machine, &value)?,
        },
    };
    Ok(machine.wrap(class, Value::bytes(bytes)))
}

fn this(machine: &Machine, given: &mut Given) -> Outcome<Rc<Vec<u8>>> {
    match given.this() {
        Value::Bytes(bytes) => Ok(bytes),
        other => Err(super::wrong_object(machine, "bytes", &other)),
    }
}

/// Most methods are the same as those of texts. Bytes that are no ASCII become letters for
/// private use, so that nothing about them is known.
const PRIVATE: u32 = 0xF700;

fn widen(bytes: &[u8]) -> Value {
    let widen = |byte: &u8| match char::from_u32(PRIVATE + u32::from(*byte)) {
        Some(letter) if !byte.is_ascii() => letter,
        _ => char::from(*byte),
    };
    bytes.iter().map(widen).collect::<String>().into()
}

fn narrow(value: Value) -> Value {
    let all = |items: &[Value]| items.iter().cloned().map(narrow).collect();
    match value {
        Value::Text(text) => Value::bytes(
            text.as_str()
                .chars()
                .map(|letter| letter as u32 as u8)
                .collect(),
        ),
        Value::List(items) => Value::list(all(&items.0.borrow())),
        Value::Tuple(items) => Value::tuple(all(&items)),
        other => other,
    }
}

fn like_text(machine: &Machine, mut given: Given, name: &str) -> Outcome {
    let bytes = this(machine, &mut given)?;
    let takes_number = matches!(name, "index" | "rindex" | "rfind" | "find" | "count");
    for (place, value) in given.list.iter_mut().enumerate() {
        *value = match value.plain() {
            Value::Int(byte @ 0..256) if place == 0 && takes_number => widen(&[byte as u8]),
            Value::Bytes(bytes) => widen(&bytes),
            Value::List(_) => widen(&bytes_of(machine, value)?),
            Value::Text(_) => return Err(bytes_of(machine, value).unwrap_err()),
            _ => continue,
        };
    }
    for (_, value) in &mut given.named {
        if let Value::Bytes(bytes) = value {
            *value = widen(&bytes.clone());
        }
    }
    let action = machine.attribute(&widen(&bytes), &machine.text(name))?;
    match machine.call(&action, given) {
        Err(error) if name.ends_with("index") && machine.is_error(&error, "ValueError") => {
            Err(machine.value_error("subsection not found"))
        }
        result => result.map(narrow),
    }
}

fn position(all: &[u8], part: &[u8]) -> Option<usize> {
    if part.is_empty() {
        return Some(0);
    }
    all.windows(part.len()).position(|one| one == part)
}

fn strip(machine: &Machine, mut given: Given, left: bool, right: bool) -> Outcome {
    let bytes = this(machine, &mut given)?;
    let [letters] = given.fixed(machine, "strip", ["bytes"], 0)?;
    let letters = match &letters {
        Value::Missing | Value::None => b" \t\n\r\x0b\x0c".to_vec(),
        letters => bytes_of(machine, letters)?,
    };
    let mut rest = &bytes[..];
    while left && rest.first().is_some_and(|byte| letters.contains(byte)) {
        rest = &rest[1..];
    }
    while right && rest.last().is_some_and(|byte| letters.contains(byte)) {
        rest = &rest[..rest.len() - 1];
    }
    Ok(Value::bytes(rest.to_vec()))
}

fn is_at_end(machine: &Machine, mut given: Given, fits: fn(&[u8], &[u8]) -> bool) -> Outcome {
    let bytes = this(machine, &mut given)?;
    let [wanted] = given.fixed(machine, "startswith", ["prefix"], 1)?;
    let all = match &wanted {
        Value::Tuple(all) => all.to_vec(),
        _ => vec![wanted.clone()],
    };
    for one in all {
        if fits(&bytes, &bytes_of(machine, &one)?) {
            return Ok(true.into());
        }
    }
    Ok(false.into())
}

const METHODS: &[Entry] = &[
    ("decode", |m, mut g| {
        let bytes = this(m, &mut g)?;
        let [encoding, errors] = g.fixed(m, "decode", ["encoding", "errors"], 0)?;
        let (encoding, errors) = (encoding.as_text(), errors.as_text());
        let encoding = encoding.as_ref().map_or("", |text| text.as_str());
        let errors = errors.as_ref().map_or("", |text| text.as_str());
        Ok(m.decode(&bytes, encoding, errors)?.into())
    }),
    ("hex", |m, mut g| {
        let bytes = this(m, &mut g)?;
        let [separator] = g.fixed(m, "hex", ["sep"], 0)?;
        let parts: Vec<String> = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let separator = separator.as_text();
        let separator = separator.as_ref().map_or("", |text| text.as_str());
        Ok(parts.join(separator).into())
    }),
    ("find", |m, mut g| {
        if g.list.len() > 3 || matches!(g.list.get(1), Some(Value::Int(_))) {
            return like_text(m, g, "find");
        }
        let bytes = this(m, &mut g)?;
        let [wanted, start] = g.fixed(m, "find", ["sub", "start"], 1)?;
        let start = if start.is_missing() {
            0
        } else {
            m.index(&start)?.max(0) as usize
        };
        let rest = bytes.get(start..).unwrap_or(&[]);
        let found = position(rest, &bytes_of(m, &wanted)?);
        Ok(found.map_or(Value::Int(-1), |at| (at + start).into()))
    }),
    ("index", |m, g| like_text(m, g, "index")),
    ("rindex", |m, g| like_text(m, g, "rindex")),
    ("rfind", |m, g| like_text(m, g, "rfind")),
    ("count", |m, g| like_text(m, g, "count")),
    ("split", |m, g| like_text(m, g, "split")),
    ("rsplit", |m, g| like_text(m, g, "rsplit")),
    ("splitlines", |m, g| like_text(m, g, "splitlines")),
    ("partition", |m, g| like_text(m, g, "partition")),
    ("rpartition", |m, g| like_text(m, g, "rpartition")),
    ("replace", |m, g| like_text(m, g, "replace")),
    ("removeprefix", |m, g| like_text(m, g, "removeprefix")),
    ("removesuffix", |m, g| like_text(m, g, "removesuffix")),
    ("center", |m, g| like_text(m, g, "center")),
    ("ljust", |m, g| like_text(m, g, "ljust")),
    ("rjust", |m, g| like_text(m, g, "rjust")),
    ("zfill", |m, g| like_text(m, g, "zfill")),
    ("expandtabs", |m, g| like_text(m, g, "expandtabs")),
    ("capitalize", |m, g| like_text(m, g, "capitalize")),
    ("swapcase", |m, g| like_text(m, g, "swapcase")),
    ("title", |m, g| like_text(m, g, "title")),
    ("isalnum", |m, g| like_text(m, g, "isalnum")),
    ("isalpha", |m, g| like_text(m, g, "isalpha")),
    ("isascii", |m, g| like_text(m, g, "isascii")),
    ("isdigit", |m, g| like_text(m, g, "isdigit")),
    ("islower", |m, g| like_text(m, g, "islower")),
    ("isspace", |m, g| like_text(m, g, "isspace")),
    ("istitle", |m, g| like_text(m, g, "istitle")),
    ("isupper", |m, g| like_text(m, g, "isupper")),
    ("translate", |m, mut g| {
        let bytes = this(m, &mut g)?;
        let [table, delete] = g.fixed(m, "translate", ["table", "delete"], 1)?;
        let table = if table.is_none() {
            None
        } else {
            Some(bytes_of(m, &table)?)
        };
        if table.as_ref().is_some_and(|table| table.len() != 256) {
            return Err(m.value_error("translation table must be 256 characters long"));
        }
        let delete = if delete.is_missing() {
            Vec::new()
        } else {
            bytes_of(m, &delete)?
        };
        let left = bytes.iter().filter(|byte| !delete.contains(byte));
        let change = |byte: &u8| {
            table
                .as_ref()
                .map_or(*byte, |table| table[usize::from(*byte)])
        };
        Ok(Value::bytes(left.map(change).collect()))
    }),
    ("join", |m, mut g| {
        let bytes = this(m, &mut g)?;
        let [items] = g.fixed(m, "join", ["iterable"], 1)?;
        let mut parts = Vec::new();
        for item in m.collect(&items)? {
            parts.push(bytes_of(m, &item)?);
        }
        Ok(Value::bytes(parts.join(&bytes[..])))
    }),
    ("startswith", |m, g| {
        is_at_end(m, g, |all, one| all.starts_with(one))
    }),
    ("endswith", |m, g| {
        is_at_end(m, g, |all, one| all.ends_with(one))
    }),
    ("strip", |m, g| strip(m, g, true, true)),
    ("lstrip", |m, g| strip(m, g, true, false)),
    ("rstrip", |m, g| strip(m, g, false, true)),
    ("upper", |m, mut g| {
        Ok(Value::bytes(this(m, &mut g)?.to_ascii_uppercase()))
    }),
    ("lower", |m, mut g| {
        Ok(Value::bytes(this(m, &mut g)?.to_ascii_lowercase()))
    }),
];

pub fn prepare(machine: &Machine) {
    let class = &machine.types.bytes;
    add(machine, class, Takes::Inner, METHODS);
    add_for_class(
        machine,
        class,
        &[
            ("maketrans", |machine, mut given| {
                given.this();
                let [from, to] = given.fixed(machine, "maketrans", ["frm", "to"], 2)?;
                let (from, to) = (bytes_of(machine, &from)?, bytes_of(machine, &to)?);
                if from.len() != to.len() {
                    let message = "maketrans arguments must have same length";
                    return Err(machine.value_error(message));
                }
                let mut table: Vec<u8> = (0..=255).collect();
                for (from, to) in from.into_iter().zip(to) {
                    table[usize::from(from)] = to;
                }
                Ok(Value::bytes(table))
            }),
            ("fromhex", |machine, mut given| {
                given.this();
                let [text] = given.fixed(machine, "fromhex", ["string"], 1)?;
                let text = super::text::text_of(machine, &text)?;
                let digits: Vec<Option<u8>> = text
                    .as_str()
                    .chars()
                    .filter(|letter| !letter.is_whitespace())
                    .map(|letter| letter.to_digit(16).map(|digit| digit as u8))
                    .collect();
                let pairs = digits.chunks(2).map(|pair| match pair {
                    [Some(high), Some(low)] => Some(high << 4 | low),
                    _ => None,
                });
                match pairs.collect::<Option<Vec<u8>>>() {
                    Some(bytes) => Ok(Value::bytes(bytes)),
                    None => {
                        let message = "non-hexadecimal number found in fromhex() arg";
                        Err(machine.value_error(message))
                    }
                }
            }),
        ],
    );
}

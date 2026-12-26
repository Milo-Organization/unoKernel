//! The methods of text.

mod bytes;
mod change;
mod find;
mod test;
use bytes::encoding_of;
use change::{expand_tabs, join, make_table, pad, replace, strip, swap_first, translate};
pub use find::lines;
use find::{find, found_or_error, is_at_end, part, partition, split};
use test::{all, is_case, is_title};
pub use test::{is_digit, is_identifier, is_space};

use super::{Entry, add};
use crate::running::machine::Machine;
use crate::values::show;
use crate::values::text::Text;
use crate::values::value::{Class, Given, Outcome, Takes, Value, Wrapper};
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

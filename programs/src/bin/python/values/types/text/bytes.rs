//! Turns bytes into text.

use crate::running::machine::Machine;
use crate::values::value::{Outcome, Value};
use alloc::format;
use alloc::string::String;

pub(super) fn encoding_of(machine: &Machine, value: &Value) -> Outcome<String> {
    match value.as_text() {
        Some(text) => Ok(text.as_str().into()),
        None if value.is_missing() || value.is_none() => Ok(String::new()),
        None => {
            let name = machine.type_name(value);
            Err(machine.type_error(format!("str() argument 'encoding' must be str, not {name}")))
        }
    }
}

impl Machine {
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

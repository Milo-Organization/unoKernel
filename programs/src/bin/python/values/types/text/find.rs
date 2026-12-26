//! Finds things in text, and takes it apart there.

use super::{is_space, text, text_of};
use crate::running::machine::Machine;
use crate::values::text::Text;
use crate::values::value::{Given, Outcome, Value};
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

/// The part of a text between two places, which can count from the end. Returns the part,
/// and where it starts in bytes.
pub(super) fn part<'a>(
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

pub(super) fn find(
    machine: &Machine,
    mut given: Given,
    name: &str,
    is_last: bool,
) -> Outcome<Option<usize>> {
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

pub(super) fn found_or_error(machine: &Machine, found: Option<usize>) -> Outcome {
    match found {
        Some(place) => Ok(place.into()),
        None => Err(machine.value_error("substring not found")),
    }
}

/// For `startswith` and `endswith`, which also take a tuple.
pub(super) fn is_at_end(
    machine: &Machine,
    mut given: Given,
    name: &str,
    is_start: bool,
) -> Outcome {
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

/// Splits at spaces, or at a text.
pub(super) fn split(machine: &Machine, mut given: Given, name: &str, is_last: bool) -> Outcome {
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

pub(super) fn partition(machine: &Machine, mut given: Given, name: &str, is_last: bool) -> Outcome {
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

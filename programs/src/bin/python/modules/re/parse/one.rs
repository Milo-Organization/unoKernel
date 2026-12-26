//! Reads the smallest parts: letters, brackets and escapes.

use super::{ASCII, DOT_ALL, IGNORE_CASE, MULTILINE, Node, Parser, Result};
use crate::modules::re::{Item, Place, Set};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl Parser {
    pub(super) fn one(&mut self) -> Result<Option<Node>> {
        let start = self.at;
        let Some(letter) = self.next() else {
            return Ok(None);
        };
        self.at += 1;
        Ok(Some(match letter {
            '.' if self.has(DOT_ALL) => Node::Any,
            '.' => Node::One(Set {
                ignores_case: false,
                ..self.set(vec![Item::One('\n')], true)
            }),
            '^' if self.has(MULTILINE) => Node::At(Place::LineStart),
            '^' => Node::At(Place::Start),
            '$' if self.has(MULTILINE) => Node::At(Place::LineEnd),
            '$' => Node::At(Place::AlmostEnd),
            '[' => self.brackets(start)?,
            '(' => return self.group(start),
            '\\' => self.escape(start)?,
            '*' | '+' | '?' => return Err(("nothing to repeat".into(), start)),
            letter => Node::One(self.set(vec![Item::One(letter)], false)),
        }))
    }

    pub(super) fn brackets(&mut self, start: usize) -> Result<Node> {
        let is_negative = self.take('^');
        let mut items = Vec::new();
        let missing = || (String::from("unterminated character set"), start);
        loop {
            let at = self.at;
            let letter = self.next().ok_or_else(missing)?;
            self.at += 1;
            if letter == ']' && !(items.is_empty()) {
                break;
            }
            let first = if letter == '\\' {
                self.escaped_item(at)?
            } else {
                Item::One(letter)
            };
            let is_range = self.next() == Some('-')
                && self
                    .letters
                    .get(self.at + 1)
                    .is_some_and(|&letter| letter != ']');
            if !is_range {
                items.push(first);
                continue;
            }
            self.at += 1;
            let place = self.at;
            let last = self.next().ok_or_else(missing)?;
            self.at += 1;
            let last = if last == '\\' {
                self.escaped_item(place)?
            } else {
                Item::One(last)
            };
            let text: String = self.letters[at..self.at].iter().collect();
            match (first, last) {
                (Item::One(first), Item::One(last)) if first <= last => {
                    items.push(Item::Range(first, last));
                }
                _ => return Err((format!("bad character range {text}"), at)),
            }
        }
        Ok(Node::One(self.set(items, is_negative)))
    }

    pub(super) fn escaped_item(&mut self, start: usize) -> Result<Item> {
        match self.next() {
            Some('b') => {
                self.at += 1;
                Ok(Item::One('\u{8}'))
            }
            _ => match self.kind_of_letter() {
                Some(item) => Ok(item),
                None => Ok(Item::One(self.escaped_letter(start)?)),
            },
        }
    }

    pub(super) fn kind_of_letter(&mut self) -> Option<Item> {
        let item = match self.next()? {
            'd' => Item::Digit(true),
            'D' => Item::Digit(false),
            's' => Item::Space(true),
            'S' => Item::Space(false),
            'w' => Item::Word(true),
            'W' => Item::Word(false),
            _ => return None,
        };
        self.at += 1;
        Some(item)
    }

    /// The letter that something after a backslash stands for.
    pub(super) fn escaped_letter(&mut self, start: usize) -> Result<char> {
        let Some(letter) = self.next() else {
            return Err(("bad escape (end of pattern)".into(), start));
        };
        self.at += 1;
        let digits = |parser: &mut Self, count: usize| {
            let part = parser.letters.get(parser.at..parser.at + count);
            let part: Option<String> = part.map(|part| part.iter().collect());
            let code = part.and_then(|part| u32::from_str_radix(&part, 16).ok());
            match code.and_then(char::from_u32) {
                Some(letter) => {
                    parser.at += count;
                    Ok(letter)
                }
                None => Err((format!("incomplete escape \\{letter}"), start)),
            }
        };
        Ok(match letter {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'f' => '\u{C}',
            'v' => '\u{B}',
            'a' => '\u{7}',
            'x' => digits(self, 2)?,
            'u' => digits(self, 4)?,
            'U' => digits(self, 8)?,
            '0'..='7' => {
                let mut code = letter as u32 - 48;
                for _ in 0..2 {
                    let Some(digit) = self.next().and_then(|letter| letter.to_digit(8)) else {
                        break;
                    };
                    code = code * 8 + digit;
                    self.at += 1;
                }
                char::from_u32(code).unwrap_or('\0')
            }
            letter if letter.is_ascii_alphanumeric() => {
                return Err((format!("bad escape \\{letter}"), start));
            }
            letter => letter,
        })
    }

    pub(super) fn escape(&mut self, start: usize) -> Result<Node> {
        if let Some(item) = self.kind_of_letter() {
            return Ok(Node::One(self.set(vec![item], false)));
        }
        let is_ascii = self.has(ASCII);
        let place = match self.next() {
            Some('A') => Some(Place::Start),
            Some('Z' | 'z') => Some(Place::End),
            Some('b') => Some(Place::Boundary(is_ascii)),
            Some('B') => Some(Place::NoBoundary(is_ascii)),
            _ => None,
        };
        if let Some(place) = place {
            self.at += 1;
            return Ok(Node::At(place));
        }
        if let Some('1'..='9') = self.next() {
            let mut group = 0;
            for _ in 0..2 {
                let Some(digit) = self.next().and_then(|letter| letter.to_digit(10)) else {
                    break;
                };
                group = group * 10 + digit as usize;
                self.at += 1;
            }
            return self.again(group, start + 1);
        }
        let letter = self.escaped_letter(start)?;
        Ok(Node::One(self.set(vec![Item::One(letter)], false)))
    }

    pub(super) fn again(&self, group: usize, start: usize) -> Result<Node> {
        if group > self.groups {
            return Err((format!("invalid group reference {group}"), start));
        }
        if self.open.contains(&group) {
            return Err(("cannot refer to an open group".into(), start));
        }
        Ok(Node::Again(group, self.has(IGNORE_CASE)))
    }

    pub(super) fn name(&mut self, end: char) -> Result<String> {
        let start = self.at;
        while self.next().is_some_and(|letter| letter != end) {
            self.at += 1;
        }
        let name: String = self.letters[start..self.at].iter().collect();
        if name.is_empty() {
            return Err(("missing group name".into(), start));
        }
        if !self.take(end) {
            return Err((format!("missing {end}, unterminated name"), start));
        }
        Ok(name)
    }

    pub(super) fn known(&self, name: &str, start: usize) -> Result<usize> {
        if let Ok(number) = name.parse() {
            return Ok(number);
        }
        let found = self.names.iter().find(|(own, _)| own == name);
        found
            .map(|(_, group)| *group)
            .ok_or_else(|| (format!("unknown group name '{name}'"), start))
    }
}

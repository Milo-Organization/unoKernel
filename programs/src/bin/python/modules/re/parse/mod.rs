//! Turns the text of a regular expression into steps.

mod one;
mod write;
use write::Writer;

use super::{Item, Place, Program, Set, Step};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

const IGNORE_CASE: u32 = 2;
const MULTILINE: u32 = 8;
const DOT_ALL: u32 = 16;
const UNICODE: u32 = 32;
const VERBOSE: u32 = 64;
const ASCII: u32 = 256;

const MOST_STEPS: usize = 200_000;
const DEEPEST: usize = 200;

#[derive(Clone, Debug)]
enum Node {
    One(Set),
    Any,
    At(Place),
    All(Vec<Node>),
    Either(Vec<Node>),
    Group(usize, Box<Node>),
    Repeat(Box<Node>, usize, usize, Kind),
    Again(usize, bool),
    Look(Box<Node>, bool, bool),
    Atomic(Box<Node>),
    If(usize, Box<Node>, Box<Node>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Greedy,
    Lazy,
    /// Never gives anything back.
    Final,
}

pub struct Parsed {
    pub program: Program,
    pub groups: usize,
    pub names: Vec<(String, usize)>,
    pub flags: u32,
}

/// What is wrong, and where.
type Problem = (String, usize);
type Result<T> = core::result::Result<T, Problem>;

struct Parser {
    letters: Vec<char>,
    at: usize,
    flags: u32,
    groups: usize,
    names: Vec<(String, usize)>,
    /// Groups that have not ended yet.
    open: Vec<usize>,
    depth: usize,
}

pub fn parse(source: &str, mut flags: u32, is_bytes: bool) -> Result<Parsed> {
    if is_bytes {
        flags |= ASCII;
    } else if flags & ASCII == 0 {
        flags |= UNICODE;
    }
    let mut parser = Parser {
        letters: source.chars().collect(),
        at: 0,
        flags,
        groups: 0,
        names: Vec::new(),
        open: Vec::new(),
        depth: 0,
    };
    let mut all_flags = flags;
    // Flags at the start are for everything.
    while let Some(more) = parser.flags_at_start() {
        all_flags |= more;
        parser.flags = all_flags;
    }
    let node = parser.either()?;
    if parser.at < parser.letters.len() {
        return Err(("unbalanced parenthesis".into(), parser.at));
    }
    let mut writer = Writer {
        steps: Vec::new(),
        slots: (parser.groups + 1) * 2,
    };
    writer.write(&node).map_err(|message| (message, 0))?;
    writer.steps.push(Step::Done);
    Ok(Parsed {
        program: Program {
            steps: writer.steps,
            slots: writer.slots,
        },
        groups: parser.groups,
        names: parser.names,
        flags: if is_bytes {
            all_flags & !ASCII
        } else {
            all_flags
        },
    })
}

fn flag_of(letter: char) -> Option<u32> {
    Some(match letter {
        'i' => IGNORE_CASE,
        'm' => MULTILINE,
        's' => DOT_ALL,
        'x' => VERBOSE,
        'a' => ASCII,
        'u' => UNICODE,
        _ => return None,
    })
}

impl Parser {
    fn next(&self) -> Option<char> {
        self.letters.get(self.at).copied()
    }

    fn take(&mut self, letter: char) -> bool {
        let is_next = self.next() == Some(letter);
        self.at += usize::from(is_next);
        is_next
    }

    fn take_text(&mut self, text: &str) -> bool {
        let count = text.chars().count();
        let is_next = self.letters[self.at..]
            .iter()
            .copied()
            .take(count)
            .eq(text.chars());
        if is_next {
            self.at += count;
        }
        is_next
    }

    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    fn set(&self, items: Vec<Item>, is_negative: bool) -> Set {
        Set {
            items,
            is_negative,
            ignores_case: self.has(IGNORE_CASE),
            is_ascii: self.has(ASCII),
        }
    }

    /// `(?i)` and others.
    fn flags_at_start(&mut self) -> Option<u32> {
        let rest = &self.letters[self.at..];
        let inside = rest.strip_prefix(&['(', '?'])?;
        let count = inside.iter().position(|&letter| letter == ')')?;
        if count == 0 {
            return None;
        }
        let mut flags = inside[..count].iter().map(|&letter| flag_of(letter));
        let flags = flags.try_fold(0, |all, flag| Some(all | flag?))?;
        self.at += count + 3;
        Some(flags)
    }

    fn either(&mut self) -> Result<Node> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(("too many groups inside of each other".into(), self.at));
        }
        let mut all = vec![self.all()?];
        while self.take('|') {
            all.push(self.all()?);
        }
        self.depth -= 1;
        Ok(match all.len() {
            1 => all.remove(0),
            _ => Node::Either(all),
        })
    }

    fn all(&mut self) -> Result<Node> {
        let mut all = Vec::new();
        while let Some(letter) = self.next() {
            if matches!(letter, '|' | ')') {
                break;
            }
            if self.has(VERBOSE) {
                if letter.is_whitespace() {
                    self.at += 1;
                    continue;
                }
                if letter == '#' {
                    while self.next().is_some_and(|letter| letter != '\n') {
                        self.at += 1;
                    }
                    continue;
                }
            }
            let start = self.at;
            let Some(node) = self.one()? else {
                continue;
            };
            all.push(self.repeated(node, start)?);
        }
        Ok(Node::All(all))
    }

    /// Looks for `*`, `+`, `?` or `{1,2}` after something.
    fn repeated(&mut self, node: Node, _start: usize) -> Result<Node> {
        let at = self.at;
        let Some((least, most)) = self.count()? else {
            return Ok(node);
        };
        if matches!(node, Node::At(_)) {
            return Err(("nothing to repeat".into(), at));
        }
        let kind = if self.take('?') {
            Kind::Lazy
        } else if self.take('+') {
            Kind::Final
        } else {
            Kind::Greedy
        };
        let again = self.at;
        if self.count()?.is_some() {
            return Err(("multiple repeat".into(), again));
        }
        Ok(Node::Repeat(Box::new(node), least, most, kind))
    }

    fn count(&mut self) -> Result<Option<(usize, usize)>> {
        let start = self.at;
        let Some(letter) = self.next() else {
            return Ok(None);
        };
        self.at += 1;
        Ok(match letter {
            '*' => Some((0, usize::MAX)),
            '+' => Some((1, usize::MAX)),
            '?' => Some((0, 1)),
            '{' => {
                let least = self.number();
                let most = if self.take(',') {
                    self.number().or(Some(usize::MAX))
                } else {
                    least
                };
                let is_empty = self.letters.get(self.at.wrapping_sub(1)) == Some(&'{');
                if !self.take('}') || is_empty {
                    self.at = start;
                    return Ok(None);
                }
                let least = least.unwrap_or(0);
                let most = most.unwrap_or(least);
                if least > most {
                    let message = "min repeat greater than max repeat";
                    return Err((message.into(), start + 1));
                }
                Some((least, most))
            }
            _ => {
                self.at = start;
                None
            }
        })
    }

    fn number(&mut self) -> Option<usize> {
        let mut number = None;
        while let Some(digit) = self.next().and_then(|letter| letter.to_digit(10)) {
            number = Some(
                number
                    .unwrap_or(0usize)
                    .saturating_mul(10)
                    .saturating_add(digit as usize),
            );
            self.at += 1;
        }
        number
    }

    fn close(&mut self, start: usize) -> Result<()> {
        if self.take(')') {
            return Ok(());
        }
        Err(("missing ), unterminated subpattern".into(), start))
    }

    fn group(&mut self, start: usize) -> Result<Option<Node>> {
        let outside = self.flags;
        let inside = |parser: &mut Self| -> Result<Box<Node>> {
            let node = parser.either()?;
            parser.close(start)?;
            parser.flags = outside;
            Ok(Box::new(node))
        };
        if !self.take('?') {
            return self.capture(start, None).map(Some);
        }
        if self.take_text("P<") {
            let at = self.at;
            let name = self.name('>')?;
            let mut letters = name.chars();
            let is_name = letters
                .next()
                .is_some_and(|letter| letter == '_' || letter.is_alphabetic())
                && letters.all(|letter| letter == '_' || letter.is_alphanumeric());
            if !is_name {
                return Err((format!("bad character in group name '{name}'"), at));
            }
            if let Some((_, group)) = self.names.iter().find(|(own, _)| *own == name) {
                let number = self.groups + 1;
                let message = format!(
                    "redefinition of group name '{name}' as group {number}; was group {group}"
                );
                return Err((message, at));
            }
            return self.capture(start, Some(name)).map(Some);
        }
        if self.take_text("P=") {
            let at = self.at;
            let name = self.name(')')?;
            let group = self.known(&name, at)?;
            return self.again(group, at).map(Some);
        }
        Ok(Some(if self.take(':') {
            *inside(self)?
        } else if self.take('=') {
            Node::Look(inside(self)?, false, false)
        } else if self.take('!') {
            Node::Look(inside(self)?, false, true)
        } else if self.take_text("<=") {
            Node::Look(inside(self)?, true, false)
        } else if self.take_text("<!") {
            Node::Look(inside(self)?, true, true)
        } else if self.take('>') {
            Node::Atomic(inside(self)?)
        } else if self.take('#') {
            while self.next().is_some_and(|letter| letter != ')') {
                self.at += 1;
            }
            self.close(start)?;
            return Ok(None);
        } else if self.take('(') {
            let at = self.at;
            let name = self.name(')')?;
            let group = self.known(&name, at)?;
            let yes = self.all()?;
            let no = if self.take('|') {
                self.all()?
            } else {
                Node::All(Vec::new())
            };
            self.close(start)?;
            Node::If(group, Box::new(yes), Box::new(no))
        } else {
            // Flags for a part, like `(?i:abc)` or `(?-i:abc)`.
            let mut is_on = true;
            loop {
                let Some(letter) = self.next() else {
                    return Err(("unexpected end of pattern".into(), self.at));
                };
                self.at += 1;
                match (letter, flag_of(letter)) {
                    ('-', _) => is_on = false,
                    (':', _) => break,
                    (_, Some(flag)) if is_on => self.flags |= flag,
                    (_, Some(flag)) => self.flags &= !flag,
                    (')', _) => {
                        let message = "global flags not at the start of the expression";
                        return Err((message.into(), start));
                    }
                    _ => return Err((format!("unknown extension ?{letter}"), start + 1)),
                }
            }
            *inside(self)?
        }))
    }

    fn capture(&mut self, start: usize, name: Option<String>) -> Result<Node> {
        let outside = self.flags;
        self.groups += 1;
        let group = self.groups;
        if let Some(name) = name {
            self.names.push((name, group));
        }
        self.open.push(group);
        let node = self.either()?;
        self.close(start)?;
        self.open.pop();
        self.flags = outside;
        Ok(Node::Group(group, Box::new(node)))
    }
}

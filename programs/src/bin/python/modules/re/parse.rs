//! Turns the text of a regular expression into steps.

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

    fn one(&mut self) -> Result<Option<Node>> {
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

    fn brackets(&mut self, start: usize) -> Result<Node> {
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

    fn escaped_item(&mut self, start: usize) -> Result<Item> {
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

    fn kind_of_letter(&mut self) -> Option<Item> {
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
    fn escaped_letter(&mut self, start: usize) -> Result<char> {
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

    fn escape(&mut self, start: usize) -> Result<Node> {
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

    fn again(&self, group: usize, start: usize) -> Result<Node> {
        if group > self.groups {
            return Err((format!("invalid group reference {group}"), start));
        }
        if self.open.contains(&group) {
            return Err(("cannot refer to an open group".into(), start));
        }
        Ok(Node::Again(group, self.has(IGNORE_CASE)))
    }

    fn name(&mut self, end: char) -> Result<String> {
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

    fn known(&self, name: &str, start: usize) -> Result<usize> {
        if let Ok(number) = name.parse() {
            return Ok(number);
        }
        let found = self.names.iter().find(|(own, _)| own == name);
        found
            .map(|(_, group)| *group)
            .ok_or_else(|| (format!("unknown group name '{name}'"), start))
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

/// How many characters it needs, if that is always the same.
fn width(node: &Node) -> Option<usize> {
    match node {
        Node::One(_) | Node::Any => Some(1),
        Node::At(_) | Node::Look(..) => Some(0),
        Node::All(all) => all.iter().try_fold(0, |sum, one| Some(sum + width(one)?)),
        Node::Either(all) => {
            let first = width(all.first()?)?;
            all.iter()
                .all(|one| width(one) == Some(first))
                .then_some(first)
        }
        Node::Group(_, inner) | Node::Atomic(inner) => width(inner),
        Node::Repeat(inner, least, most, _) if least == most => Some(width(inner)? * least),
        Node::If(_, yes, no) => width(yes).filter(|&yes| width(no) == Some(yes)),
        Node::Repeat(..) | Node::Again(..) => None,
    }
}

fn can_be_empty(node: &Node) -> bool {
    match node {
        Node::One(_) | Node::Any => false,
        Node::All(all) => all.iter().all(can_be_empty),
        Node::Either(all) => all.iter().any(can_be_empty),
        Node::Group(_, inner) | Node::Atomic(inner) => can_be_empty(inner),
        Node::Repeat(inner, least, ..) => *least == 0 || can_be_empty(inner),
        _ => true,
    }
}

struct Writer {
    steps: Vec<Step>,
    slots: usize,
}

impl Writer {
    fn write(&mut self, node: &Node) -> core::result::Result<(), String> {
        if self.steps.len() > MOST_STEPS {
            return Err("the pattern is too big".into());
        }
        match node {
            Node::One(set) => self.steps.push(Step::One(set.clone())),
            Node::Any => self.steps.push(Step::Any),
            Node::At(place) => self.steps.push(Step::At(*place)),
            Node::Again(group, ignores_case) => self.steps.push(Step::Again(*group, *ignores_case)),
            Node::All(all) => all.iter().try_for_each(|one| self.write(one))?,
            Node::Either(all) => {
                let mut ends = Vec::new();
                for (place, one) in all.iter().enumerate() {
                    let split = self.steps.len();
                    let is_last = place + 1 == all.len();
                    if !is_last {
                        self.steps.push(Step::Done);
                    }
                    self.write(one)?;
                    if !is_last {
                        ends.push(self.steps.len());
                        self.steps.push(Step::Done);
                        self.steps[split] = Step::Split(split + 1, self.steps.len());
                    }
                }
                let end = self.steps.len();
                ends.into_iter()
                    .for_each(|place| self.steps[place] = Step::Jump(end));
            }
            Node::Group(group, inner) => {
                self.steps.push(Step::Save(group * 2));
                self.write(inner)?;
                self.steps.push(Step::Save(group * 2 + 1));
            }
            Node::Look(inner, is_behind, is_negative) => {
                let back = if *is_behind {
                    Some(width(inner).ok_or("look-behind requires fixed-width pattern")?)
                } else {
                    None
                };
                let start = self.steps.len();
                self.steps.push(Step::Done);
                self.write(inner)?;
                self.steps.push(Step::Done);
                self.steps[start] = Step::Look {
                    after: self.steps.len(),
                    back,
                    is_negative: *is_negative,
                };
            }
            Node::Atomic(inner) => self.atomic(|writer| writer.write(inner))?,
            Node::If(group, yes, no) => {
                let start = self.steps.len();
                self.steps.push(Step::Done);
                self.write(yes)?;
                let jump = self.steps.len();
                self.steps.push(Step::Done);
                self.steps[start] = Step::IfNot(*group, self.steps.len());
                self.write(no)?;
                self.steps[jump] = Step::Jump(self.steps.len());
            }
            Node::Repeat(inner, least, most, kind) => self.repeat(inner, *least, *most, *kind)?,
        }
        Ok(())
    }

    fn atomic(
        &mut self,
        write: impl FnOnce(&mut Self) -> core::result::Result<(), String>,
    ) -> core::result::Result<(), String> {
        let start = self.steps.len();
        self.steps.push(Step::Done);
        write(self)?;
        self.steps.push(Step::Done);
        self.steps[start] = Step::Atomic(self.steps.len());
        Ok(())
    }

    fn repeat(
        &mut self,
        inner: &Node,
        least: usize,
        most: usize,
        kind: Kind,
    ) -> core::result::Result<(), String> {
        let set = match inner {
            Node::One(set) => Some(Some(set.clone())),
            Node::Any => Some(None),
            _ => None,
        };
        if let Some(set) = set {
            self.steps.push(Step::Many {
                set,
                least,
                most,
                is_greedy: kind != Kind::Lazy,
                is_final: kind == Kind::Final,
            });
            return Ok(());
        }
        if kind == Kind::Final {
            return self.atomic(|writer| writer.repeat(inner, least, most, Kind::Greedy));
        }
        let split = |first, second| match kind {
            Kind::Lazy => Step::Split(second, first),
            _ => Step::Split(first, second),
        };
        for _ in 0..least {
            self.write(inner)?;
        }
        if most == usize::MAX {
            let start = self.steps.len();
            self.steps.push(Step::Done);
            let slot = self.slots;
            let is_risky = can_be_empty(inner);
            if is_risky {
                self.slots += 1;
                self.steps.push(Step::Save(slot));
            }
            self.write(inner)?;
            if is_risky {
                // After this one comes the jump back.
                self.steps.push(Step::Progress(slot, self.steps.len() + 2));
            }
            self.steps.push(Step::Jump(start));
            self.steps[start] = split(start + 1, self.steps.len());
            return Ok(());
        }
        let mut splits = Vec::new();
        for _ in least..most {
            splits.push(self.steps.len());
            self.steps.push(Step::Done);
            self.write(inner)?;
        }
        let end = self.steps.len();
        splits
            .into_iter()
            .for_each(|place| self.steps[place] = split(place + 1, end));
        Ok(())
    }
}

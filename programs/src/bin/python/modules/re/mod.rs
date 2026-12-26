//! Regular expressions. `parse.rs` turns a pattern into steps, and this follows them. If
//! something does not fit, it goes back to the last choice.

mod parse;

use crate::running::machine::Machine;
use crate::values::types::Entry;
use crate::values::value::{Given, Outcome, Value};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// What one character can be.
#[derive(Clone, Debug)]
enum Item {
    One(char),
    Range(char, char),
    Digit(bool),
    Space(bool),
    Word(bool),
}

#[derive(Clone, Debug)]
struct Set {
    items: Vec<Item>,
    is_negative: bool,
    ignores_case: bool,
    is_ascii: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Start,
    End,
    LineStart,
    LineEnd,
    /// The end, or before a new line that is the last character.
    AlmostEnd,
    Boundary(bool),
    NoBoundary(bool),
}

#[derive(Clone, Debug)]
enum Step {
    One(Set),
    Any,
    At(Place),
    /// Remembers the place in a slot.
    Save(usize),
    Jump(usize),
    /// Goes on with the first one, and with the second one if that does not fit.
    Split(usize, usize),
    /// Many characters of one kind.
    Many {
        set: Option<Set>,
        least: usize,
        most: usize,
        is_greedy: bool,
        is_final: bool,
    },
    /// Jumps if nothing has happened since the place in the slot, so that loops end.
    Progress(usize, usize),
    Again(usize, bool),
    /// Looks at what is before or after this. That ends with `Done`, and the number is the
    /// step after it.
    Look {
        after: usize,
        back: Option<usize>,
        is_negative: bool,
    },
    /// Never goes back into this.
    Atomic(usize),
    /// Jumps if a group has not matched.
    IfNot(usize, usize),
    Done,
}

struct Program {
    steps: Vec<Step>,
    slots: usize,
}

enum Choice {
    Go {
        step: usize,
        at: usize,
    },
    /// Fewer and fewer characters.
    Less {
        step: usize,
        least: usize,
        at: usize,
    },
    /// More and more characters, as long as they fit.
    More {
        step: usize,
        at: usize,
        left: usize,
    },
    Restore {
        slot: usize,
        old: usize,
    },
}

const NOWHERE: usize = usize::MAX;

fn is_word(letter: char, is_ascii: bool) -> bool {
    letter == '_'
        || if is_ascii {
            letter.is_ascii_alphanumeric()
        } else {
            letter.is_alphanumeric()
        }
}

fn lower(letter: char) -> char {
    letter.to_lowercase().next().unwrap_or(letter)
}

fn upper(letter: char) -> char {
    let mut all = letter.to_uppercase();
    match (all.next(), all.next()) {
        (Some(upper), None) => upper,
        _ => letter,
    }
}

impl Set {
    fn has(&self, letter: char) -> bool {
        let is_in = |letter: char| {
            self.items.iter().any(|item| match *item {
                Item::One(one) => one == letter,
                Item::Range(from, to) => from <= letter && letter <= to,
                Item::Digit(is) if self.is_ascii => letter.is_ascii_digit() == is,
                Item::Digit(is) => crate::values::types::text::is_digit(letter) == is,
                Item::Space(is) if self.is_ascii => matches!(letter, ' ' | '\t'..='\r') == is,
                Item::Space(is) => {
                    (letter.is_whitespace() || matches!(letter, '\x1C'..='\x1F')) == is
                }
                Item::Word(is) => is_word(letter, self.is_ascii) == is,
            })
        };
        let found =
            is_in(letter) || self.ignores_case && (is_in(lower(letter)) || is_in(upper(letter)));
        found != self.is_negative
    }
}

struct Matcher<'a> {
    machine: &'a Machine,
    program: &'a Program,
    text: &'a [char],
    end: usize,
    slots: Vec<usize>,
    choices: Vec<Choice>,
    patience: u32,
    /// The match may not end here, because there was an empty one before.
    not_at: usize,
    /// How many patterns inside of others are being tried.
    depth: u32,
}

impl Matcher<'_> {
    fn set_slot(&mut self, slot: usize, at: usize) {
        let old = core::mem::replace(&mut self.slots[slot], at);
        self.choices.push(Choice::Restore { slot, old });
    }

    fn is_at(&self, place: Place, at: usize) -> bool {
        let is_word = |at: usize, is_ascii| {
            at < self.end
                && self
                    .text
                    .get(at)
                    .is_some_and(|&letter| is_word(letter, is_ascii))
        };
        let is_edge = |is_ascii| (at > 0 && is_word(at - 1, is_ascii)) != is_word(at, is_ascii);
        match place {
            Place::Start => at == 0,
            Place::End => at == self.end,
            Place::LineStart => at == 0 || self.text[at - 1] == '\n',
            Place::LineEnd => at == self.end || self.text[at] == '\n',
            Place::AlmostEnd => at == self.end || at + 1 == self.end && self.text[at] == '\n',
            Place::Boundary(is_ascii) => is_edge(is_ascii),
            Place::NoBoundary(is_ascii) => !is_edge(is_ascii),
        }
    }

    /// Goes back to the last choice after `bottom`. Returns the next step and the place.
    fn back(&mut self, bottom: usize) -> Option<(usize, usize)> {
        while self.choices.len() > bottom {
            match self.choices.pop()? {
                Choice::Go { step, at } => return Some((step, at)),
                Choice::Less { step, least, at } => {
                    if at - 1 > least {
                        self.choices.push(Choice::Less {
                            step,
                            least,
                            at: at - 1,
                        });
                    }
                    return Some((step + 1, at - 1));
                }
                Choice::More { step, at, left } => {
                    if let Step::Many { set, .. } = &self.program.steps[step]
                        && at < self.end
                        && set.as_ref().is_none_or(|set| set.has(self.text[at]))
                    {
                        if left > 1 {
                            self.choices.push(Choice::More {
                                step,
                                at: at + 1,
                                left: left - 1,
                            });
                        }
                        return Some((step + 1, at + 1));
                    }
                }
                Choice::Restore { slot, old } => self.slots[slot] = old,
            }
        }
        None
    }

    /// Follows the steps. Returns where the match ends.
    fn run(&mut self, mut step: usize, mut at: usize, is_whole: bool) -> Outcome<Option<usize>> {
        let bottom = self.choices.len();
        let program = self.program;
        loop {
            self.patience += 1;
            if self.patience & 0xFFFF == 0 {
                self.machine.look_for_stop_now()?;
            }
            let fits = match &program.steps[step] {
                Step::One(set) => {
                    let fits = at < self.end && set.has(self.text[at]);
                    at += 1;
                    fits
                }
                Step::Any => {
                    at += 1;
                    at <= self.end
                }
                Step::At(place) => self.is_at(*place, at),
                Step::Save(slot) => {
                    self.set_slot(*slot, at);
                    true
                }
                Step::Jump(to) => {
                    step = *to;
                    continue;
                }
                Step::Split(first, second) => {
                    self.choices.push(Choice::Go { step: *second, at });
                    step = *first;
                    continue;
                }
                Step::Many {
                    set,
                    least,
                    most,
                    is_greedy,
                    is_final,
                } => {
                    let limit = if *is_greedy { *most } else { *least };
                    let last = at.saturating_add(limit).min(self.end);
                    let mut stop = at;
                    while stop < last && set.as_ref().is_none_or(|set| set.has(self.text[stop])) {
                        stop += 1;
                    }
                    let first = at + least;
                    at = stop;
                    if stop < first {
                        false
                    } else {
                        if *is_greedy && !is_final && stop > first {
                            self.choices.push(Choice::Less {
                                step,
                                least: first,
                                at: stop,
                            });
                        } else if !is_greedy && most > least {
                            let left = most - least;
                            self.choices.push(Choice::More { step, at, left });
                        }
                        true
                    }
                }
                Step::Progress(slot, end) => {
                    if self.slots[*slot] == at {
                        step = *end;
                        continue;
                    }
                    true
                }
                Step::Again(group, ignores_case) => {
                    let (from, to) = (self.slots[group * 2], self.slots[group * 2 + 1]);
                    if from == NOWHERE || to == NOWHERE || to - from > self.end - at {
                        false
                    } else {
                        let length = to - from;
                        let pairs = self.text[from..to].iter().zip(&self.text[at..at + length]);
                        at += length;
                        pairs
                            .into_iter()
                            .all(|(a, b)| a == b || *ignores_case && lower(*a) == lower(*b))
                    }
                }
                Step::Look {
                    after,
                    back,
                    is_negative,
                } => {
                    let start = match back {
                        Some(width) => at.checked_sub(*width),
                        None => Some(at),
                    };
                    let before = self.choices.len();
                    let found = match start {
                        Some(start) => self.run_inside(step + 1, start)?,
                        None => None,
                    };
                    self.forget(before, found.is_some() && *is_negative);
                    if found.is_some() == *is_negative {
                        false
                    } else {
                        step = *after;
                        continue;
                    }
                }
                Step::Atomic(after) => {
                    let before = self.choices.len();
                    match self.run_inside(step + 1, at)? {
                        Some(end) => {
                            self.forget(before, false);
                            at = end;
                            step = *after;
                            continue;
                        }
                        None => false,
                    }
                }
                Step::IfNot(group, to) => {
                    if self.slots[group * 2 + 1] == NOWHERE {
                        step = *to;
                        continue;
                    }
                    true
                }
                Step::Done => {
                    let is_enough = self.not_at != at || self.depth > 0;
                    if is_enough && (!is_whole || at == self.end) {
                        return Ok(Some(at));
                    }
                    false
                }
            };
            if fits {
                step += 1;
            } else {
                match self.back(bottom) {
                    Some(next) => (step, at) = next,
                    None => return Ok(None),
                }
            }
        }
    }

    /// Drops the choices since then. What the slots had before is still needed, if it does
    /// not get restored now.
    fn forget(&mut self, bottom: usize, restores: bool) {
        if restores {
            while self.choices.len() > bottom {
                if let Some(Choice::Restore { slot, old }) = self.choices.pop() {
                    self.slots[slot] = old;
                }
            }
            return;
        }
        let new = self.choices.split_off(bottom);
        let kept = new
            .into_iter()
            .filter(|choice| matches!(choice, Choice::Restore { .. }));
        self.choices.extend(kept);
    }

    /// Tries a pattern that is inside of another one.
    fn run_inside(&mut self, step: usize, at: usize) -> Outcome<Option<usize>> {
        self.depth += 1;
        let result = self.run(step, at, false);
        self.depth -= 1;
        result
    }

    /// Tries to match at one place.
    fn try_at(&mut self, at: usize, is_whole: bool) -> Outcome<Option<usize>> {
        self.choices.clear();
        self.slots.fill(NOWHERE);
        self.run(0, at, is_whole)
    }
}

fn program(machine: &Machine, value: &Value) -> Outcome<Rc<Program>> {
    if let Value::Opaque(any) = value
        && let Ok(program) = any.clone().downcast::<Program>()
    {
        return Ok(program);
    }
    Err(machine.type_error("this is no pattern"))
}

/// Finds matches. `mode` says whether they have to start or also end right there.
fn find(machine: &Machine, given: Given) -> Outcome {
    let names = ["program", "text", "start", "end", "mode", "most"];
    let [own, text, start, end, mode, most] = given.fixed(machine, "find", names, 6)?;
    let program = program(machine, &own)?;
    let letters: Vec<char> = match text.plain() {
        Value::Bytes(bytes) => bytes.iter().map(|&byte| char::from(byte)).collect(),
        text => super::text(machine, &text)?.chars().collect(),
    };
    let place = |value: &Value| -> Outcome<usize> {
        Ok((machine.index(value)?.max(0) as usize).min(letters.len()))
    };
    let (mut at, end) = (place(&start)?, place(&end)?);
    let (mode, most) = (machine.index(&mode)?, machine.index(&most)? as usize);
    let mut matcher = Matcher {
        machine,
        program: &program,
        text: &letters,
        end,
        slots: vec![NOWHERE; program.slots],
        choices: Vec::new(),
        patience: 0,
        not_at: NOWHERE,
        depth: 0,
    };
    let mut all = Vec::new();
    while at <= end && all.len() < most {
        let Some(stop) = matcher.try_at(at, mode == 2)? else {
            if mode != 0 {
                break;
            }
            at += 1;
            continue;
        };
        matcher.slots[0] = at;
        matcher.slots[1] = stop;
        let slots = matcher
            .slots
            .iter()
            .map(|&at| Value::Int(if at == NOWHERE { -1 } else { at as i64 }));
        all.push(Value::tuple(slots.collect()));
        // After an empty match, only one that is not empty can begin at the same place.
        matcher.not_at = if stop == at { at } else { NOWHERE };
        at = stop;
    }
    Ok(Value::list(all))
}

pub const FUNCTIONS: &[Entry] = &[
    // Returns the program, the number of groups, their names, and the flags.
    ("compile", |m, g| {
        let [pattern, flags] = g.fixed(m, "compile", ["pattern", "flags"], 2)?;
        let is_bytes = matches!(pattern.plain(), Value::Bytes(_));
        let source: String = match pattern.plain() {
            Value::Bytes(bytes) => bytes.iter().map(|&byte| char::from(byte)).collect(),
            pattern => super::text(m, &pattern)?,
        };
        let flags = m.index(&flags)? as u32;
        match parse::parse(&source, flags, is_bytes) {
            Ok(parsed) => {
                let names = parsed
                    .names
                    .iter()
                    .map(|(name, group)| Value::tuple(vec![name.as_str().into(), (*group).into()]));
                Ok(Value::tuple(vec![
                    Value::Opaque(Rc::new(parsed.program)),
                    parsed.groups.into(),
                    Value::list(names.collect()),
                    Value::Int(parsed.flags.into()),
                ]))
            }
            // The Python part makes its own exception from this.
            Err((message, at)) => Ok(Value::tuple(vec![message.into(), at.into()])),
        }
    }),
    ("find", find),
];

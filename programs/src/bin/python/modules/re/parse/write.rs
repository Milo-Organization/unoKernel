//! Turns what was read into steps.

use super::{Kind, MOST_STEPS, Node};
use crate::modules::re::Step;
use alloc::string::String;
use alloc::vec::Vec;

/// How many characters it needs, if that is always the same.
pub(super) fn width(node: &Node) -> Option<usize> {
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

pub(super) fn can_be_empty(node: &Node) -> bool {
    match node {
        Node::One(_) | Node::Any => false,
        Node::All(all) => all.iter().all(can_be_empty),
        Node::Either(all) => all.iter().any(can_be_empty),
        Node::Group(_, inner) | Node::Atomic(inner) => can_be_empty(inner),
        Node::Repeat(inner, least, ..) => *least == 0 || can_be_empty(inner),
        _ => true,
    }
}

pub(super) struct Writer {
    pub(super) steps: Vec<Step>,
    pub(super) slots: usize,
}

impl Writer {
    pub(super) fn write(&mut self, node: &Node) -> core::result::Result<(), String> {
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

    pub(super) fn atomic(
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

    pub(super) fn repeat(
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

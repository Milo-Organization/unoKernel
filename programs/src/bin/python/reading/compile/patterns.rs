//! Steps for `match`. Every value that a pattern looks at gets a slot of its own, so
//! nothing is left on the stack when one does not fit.

use super::{Compiler, Result};
use crate::reading::code::Op;
use crate::reading::tree::{Case, Compare, Expression, Pattern};
use crate::values::value::Value;
use alloc::vec::Vec;

impl<'a> Compiler<'a> {
    pub(super) fn match_cases(&mut self, subject: &'a Expression, cases: &'a [Case]) -> Result {
        self.expression(subject)?;
        let slot = self.hidden();
        self.emit(Op::StoreLocal(slot));
        let mut ends = Vec::new();
        for case in cases {
            let mut fails = Vec::new();
            self.pattern(slot, &case.pattern, &mut fails)?;
            if let Some(condition) = &case.condition {
                fails.extend(self.jump_if_false(condition)?);
            }
            self.block(&case.body)?;
            ends.push(self.emit(Op::Jump(0)));
            self.land_all(fails);
        }
        self.land_all(ends);
        Ok(())
    }

    fn compare(&mut self, slot: u32, value: &'a Expression, how: Compare) -> Result<usize> {
        self.emit(Op::LoadLocal(slot));
        self.expression(value)?;
        self.emit(Op::Compare(how));
        Ok(self.emit(Op::JumpIfFalse(0)))
    }

    /// Puts values from the stack into new slots, and looks at each of them.
    fn parts(&mut self, parts: &[&'a Pattern], fails: &mut Vec<usize>) -> Result {
        let slots: Vec<u32> = parts.iter().map(|_| self.hidden()).collect();
        for &slot in &slots {
            self.emit(Op::StoreLocal(slot));
        }
        for (part, slot) in parts.iter().zip(slots) {
            self.pattern(slot, part, fails)?;
        }
        Ok(())
    }

    /// The top value is a tuple with something for each part, or `None`.
    fn parts_or_none(&mut self, parts: &[&'a Pattern], fails: &mut Vec<usize>) -> Result {
        let slot = self.hidden();
        self.emit(Op::StoreLocal(slot));
        self.emit(Op::LoadLocal(slot));
        self.none();
        self.emit(Op::Compare(Compare::IsNot));
        fails.push(self.emit(Op::JumpIfFalse(0)));
        self.emit(Op::LoadLocal(slot));
        self.emit(Op::Unpack(parts.len() as u32));
        self.parts(parts, fails)
    }

    fn pattern(&mut self, slot: u32, pattern: &'a Pattern, fails: &mut Vec<usize>) -> Result {
        match pattern {
            Pattern::Any(name) | Pattern::Star(name) => {
                if let Some(name) = name {
                    self.emit(Op::LoadLocal(slot));
                    self.store(name);
                }
            }
            Pattern::Value(value) => fails.push(self.compare(slot, value, Compare::Equal)?),
            Pattern::Same(value) => fails.push(self.compare(slot, value, Compare::Is)?),
            Pattern::Sequence(all) => {
                let star = all.iter().position(|one| matches!(one, Pattern::Star(_)));
                let count = all.len() - usize::from(star.is_some());
                self.emit(Op::LoadLocal(slot));
                self.emit(Op::IsSequence(count as u32, star.is_none()));
                fails.push(self.emit(Op::JumpIfFalse(0)));
                self.emit(Op::LoadLocal(slot));
                match star {
                    Some(place) => {
                        let after = (all.len() - place - 1) as u16;
                        self.emit(Op::UnpackStar(place as u16, after));
                    }
                    None => {
                        self.emit(Op::Unpack(count as u32));
                    }
                }
                let parts: Vec<&Pattern> = all.iter().collect();
                self.parts(&parts, fails)?;
            }
            Pattern::Mapping(items, rest) => {
                self.emit(Op::LoadLocal(slot));
                self.keys(items)?;
                self.emit(Op::HasKeys);
                let parts: Vec<&Pattern> = items.iter().map(|(_, one)| one).collect();
                self.parts_or_none(&parts, fails)?;
                if let Some(rest) = rest {
                    self.emit(Op::LoadLocal(slot));
                    self.keys(items)?;
                    self.emit(Op::OtherKeys);
                    self.store(rest);
                }
            }
            Pattern::Class(class, positional, named) => {
                self.emit(Op::LoadLocal(slot));
                self.expression(class)?;
                let names = named
                    .iter()
                    .map(|(name, _)| Value::Text(self.machine.text(name)));
                let names = Value::tuple(names.collect());
                let names = self.constant_place(names);
                self.emit(Op::FitsClass(positional.len() as u32, names));
                let named = named.iter().map(|(_, one)| one);
                let parts: Vec<&Pattern> = positional.iter().chain(named).collect();
                self.parts_or_none(&parts, fails)?;
            }
            Pattern::Or(all) => {
                let mut ends = Vec::new();
                for (place, one) in all.iter().enumerate() {
                    if place + 1 == all.len() {
                        self.pattern(slot, one, fails)?;
                        break;
                    }
                    let mut others = Vec::new();
                    self.pattern(slot, one, &mut others)?;
                    ends.push(self.emit(Op::Jump(0)));
                    self.land_all(others);
                }
                self.land_all(ends);
            }
            Pattern::As(inner, name) => {
                self.pattern(slot, inner, fails)?;
                self.emit(Op::LoadLocal(slot));
                self.store(name);
            }
        }
        Ok(())
    }

    fn keys(&mut self, items: &'a [(Expression, Pattern)]) -> Result {
        for (key, _) in items {
            self.expression(key)?;
        }
        self.emit(Op::BuildTuple(items.len() as u32));
        Ok(())
    }
}

//! Leaving loops, `try` and `with` early, by `return`, `break` or `continue`.

use super::{Compiler, Result};
use crate::reading::code::Op;
use crate::reading::tree::Statement;
use crate::values::value::Value;
use alloc::vec::Vec;

/// What is around a statement, and has to be left properly.
#[derive(Clone, Copy)]
pub enum Around<'a> {
    Loop {
        number: usize,
        start: u32,
        /// `for` keeps an iterator on the stack.
        has_iterator: bool,
    },
    /// Exceptions get handled.
    Handled,
    /// The same, and this block has to run in any case.
    Finally(&'a [Statement]),
    /// An exception is being handled.
    Error,
    /// The same, with the exception still on the stack.
    ErrorOnStack,
    With,
}

impl<'a> Compiler<'a> {
    /// Leaves everything but the first `keep` things around the statement.
    fn leave(&mut self, keep: usize) -> Result {
        let left = self.unit.around.split_off(keep);
        for (place, around) in left.iter().enumerate().rev() {
            match around {
                Around::Loop { has_iterator, .. } => {
                    if *has_iterator {
                        self.emit(Op::Pop);
                    }
                }
                Around::Handled => {
                    self.emit(Op::EndHandle);
                }
                Around::Finally(block) => {
                    self.emit(Op::EndHandle);
                    self.unit.around.extend_from_slice(&left[..place]);
                    self.block(block)?;
                    self.unit.around.truncate(keep);
                }
                Around::Error | Around::ErrorOnStack => {
                    self.emit(Op::EndHandle);
                    self.emit(Op::EndError);
                    if matches!(around, Around::ErrorOnStack) {
                        self.emit(Op::Pop);
                    }
                }
                Around::With => {
                    self.emit(Op::EndHandle);
                    self.emit(Op::LeaveWith);
                }
            }
        }
        self.unit.around.extend(left);
        Ok(())
    }

    /// Returns the value on the stack.
    pub(super) fn return_value(&mut self) -> Result {
        let is_plain = |around: &Around| matches!(around, Around::Loop { .. });
        if self.unit.around.iter().all(is_plain) {
            self.emit(Op::Return);
            return Ok(());
        }
        let slot = self.hidden();
        self.emit(Op::StoreLocal(slot));
        self.leave(0)?;
        self.emit(Op::LoadLocal(slot));
        self.emit(Op::Return);
        Ok(())
    }

    fn innermost_loop(&self) -> Option<(usize, usize, u32, bool)> {
        let around = self.unit.around.iter().enumerate().rev();
        around
            .filter_map(|(place, around)| match around {
                Around::Loop {
                    number,
                    start,
                    has_iterator,
                } => Some((place, *number, *start, *has_iterator)),
                _ => None,
            })
            .next()
    }

    pub(super) fn break_loop(&mut self) -> Result {
        let Some((place, number, _, has_iterator)) = self.innermost_loop() else {
            return Err(self.problem("'break' outside loop"));
        };
        self.leave(place + 1)?;
        if has_iterator {
            self.emit(Op::Pop);
        }
        let jump = self.emit(Op::Jump(0));
        self.unit.breaks.push((number, jump));
        Ok(())
    }

    pub(super) fn continue_loop(&mut self) -> Result {
        let Some((place, _, start, _)) = self.innermost_loop() else {
            return Err(self.problem("'continue' not properly in loop"));
        };
        self.leave(place + 1)?;
        self.emit(Op::Jump(start));
        Ok(())
    }

    /// Runs the body of a loop. `start` is where it goes on.
    pub(super) fn loop_body(
        &mut self,
        start: u32,
        has_iterator: bool,
        body: &'a [Statement],
    ) -> Result<usize> {
        let number = self.unit.loops;
        self.unit.loops += 1;
        self.unit.around.push(Around::Loop {
            number,
            start,
            has_iterator,
        });
        self.block(body)?;
        self.unit.around.pop();
        self.emit(Op::Jump(start));
        Ok(number)
    }

    pub(super) fn land_breaks(&mut self, number: usize) {
        let breaks = core::mem::take(&mut self.unit.breaks);
        let (own, others): (Vec<_>, Vec<_>) = breaks.into_iter().partition(|one| one.0 == number);
        self.unit.breaks = others;
        for (_, jump) in own {
            self.land(jump);
        }
    }

    /// `action` runs with something around it.
    pub(super) fn with_around(
        &mut self,
        around: Around<'a>,
        action: impl FnOnce(&mut Self) -> Result,
    ) -> Result {
        self.unit.around.push(around);
        let result = action(self);
        self.unit.around.pop();
        result
    }

    /// Runs `body`, and then `finally` in any case.
    pub(super) fn finally(
        &mut self,
        finally: &'a [Statement],
        body: impl FnOnce(&mut Self) -> Result,
    ) -> Result {
        if finally.is_empty() {
            return body(self);
        }
        let handle = self.emit(Op::Handle(0));
        self.with_around(Around::Finally(finally), body)?;
        self.emit(Op::EndHandle);
        self.block(finally)?;
        let end = self.emit(Op::Jump(0));

        self.land(handle);
        self.emit(Op::BeginError);
        let other = self.emit(Op::Handle(0));
        self.with_around(Around::ErrorOnStack, |compiler| compiler.block(finally))?;
        self.emit(Op::EndHandle);
        self.emit(Op::EndError);
        self.emit(Op::PassOn);
        self.land(other);
        self.emit(Op::EndError);
        self.emit(Op::PassOn);
        self.land(end);
        Ok(())
    }

    /// One of the things that `with` opens, and what happens while it is open.
    pub(super) fn with(
        &mut self,
        store: impl FnOnce(&mut Self) -> Result,
        body: impl FnOnce(&mut Self) -> Result,
    ) -> Result {
        self.emit(Op::EnterWith);
        let handle = self.emit(Op::HandleBelow(0));
        self.with_around(Around::With, |compiler| {
            store(compiler)?;
            body(compiler)
        })?;
        self.emit(Op::EndHandle);
        self.emit(Op::LeaveWith);
        let end = self.emit(Op::Jump(0));

        self.land(handle);
        self.emit(Op::BeginError);
        let other = self.emit(Op::Handle(0));
        self.emit(Op::LeaveWithError);
        self.emit(Op::EndHandle);
        self.emit(Op::EndError);
        let settled = self.emit(Op::JumpIfTrue(0));
        self.emit(Op::PassOn);
        self.land(other);
        self.emit(Op::EndError);
        self.emit(Op::PassOn);
        self.land(settled);
        self.emit(Op::Pop);
        self.emit(Op::Pop);
        self.land(end);
        Ok(())
    }

    pub(super) fn none(&mut self) {
        self.constant(Value::None);
    }
}

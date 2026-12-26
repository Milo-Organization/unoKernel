//! Runs the steps of a function, one after the other.

mod errors;
mod names;
mod resume;
mod steps;
mod unpack;

use super::machine::Machine;
use crate::reading::code::Code;
use crate::values::dict::SharedDict;
use crate::values::value::{Outcome, SharedCell, Value};
use alloc::rc::Rc;
use alloc::vec::Vec;

/// A function that runs, or one that can go on later.
pub struct Frame {
    pub code: Rc<Code>,
    pub globals: SharedDict,
    /// The names of a class while its body runs, or those that `exec` got.
    pub names: Option<SharedDict>,
    /// What `__prepare__` made for the body of a class, if that is no plain dictionary.
    pub space: Option<Value>,
    /// Begins with the slots of the function.
    pub stack: Vec<Value>,
    pub cells: Vec<SharedCell>,
    pub handlers: Vec<Handler>,
    pub at: usize,
    /// The exceptions that it handles, while it waits.
    pub handled: Vec<Value>,
}

/// Where to go on if something fails.
#[derive(Clone, Copy)]
pub struct Handler {
    target: u32,
    height: usize,
    handled: usize,
}

pub enum Exit {
    Return(Value),
    Yield(Value),
}

/// What a generator has done.
pub enum Step {
    Yielded(Value),
    Returned(Value),
}

impl Frame {
    fn pop(&mut self) -> Value {
        self.stack.pop().unwrap_or(Value::Missing)
    }

    fn push(&mut self, value: Value) {
        self.stack.push(value);
    }

    fn top(&self) -> &Value {
        self.below(0)
    }

    fn below(&self, depth: usize) -> &Value {
        let place = self.stack.len().wrapping_sub(depth + 1);
        self.stack.get(place).unwrap_or(&Value::Missing)
    }

    fn take(&mut self, count: usize) -> Vec<Value> {
        self.stack.split_off(self.stack.len() - count)
    }
}

impl Machine {
    /// Runs a frame until it returns something. `sent` is for one that waits.
    pub fn run(&self, frame: &mut Frame, sent: Option<Outcome>) -> Outcome<Exit> {
        let outside = self.globals.replace(frame.globals.clone());
        let result = self.run_inside(frame, sent);
        self.globals.replace(outside);
        result
    }

    fn run_inside(&self, frame: &mut Frame, sent: Option<Outcome>) -> Outcome<Exit> {
        let code = frame.code.clone();
        let before = self.handled.borrow().len();
        self.handled.borrow_mut().append(&mut frame.handled);
        let mut failed = match sent {
            Some(Ok(value)) => {
                frame.push(value);
                None
            }
            Some(Err(error)) => Some(error),
            None => None,
        };
        loop {
            let error = match failed.take() {
                Some(error) => error,
                None => match self.steps(frame, &code, before) {
                    Ok(exit) => {
                        frame.handled = self.handled.borrow_mut().split_off(before);
                        return Ok(exit);
                    }
                    Err(error) => error,
                },
            };
            self.note(&error, &code, frame.at.saturating_sub(1));
            let Some(handler) = frame.handlers.pop() else {
                self.handled.borrow_mut().truncate(before);
                return Err(error);
            };
            self.handled.borrow_mut().truncate(before + handler.handled);
            frame.stack.truncate(handler.height);
            frame.push(error);
            frame.at = handler.target as usize;
        }
    }

    /// Calls what is below `count` arguments on the stack.
    fn call_top(&self, frame: &mut Frame, count: usize) -> Outcome {
        let place = frame.stack.len() - count;
        if let Value::Function(function) = &frame.stack[place - 1] {
            let function = function.clone();
            let code = &function.code;
            // Most calls have just the arguments that a function wants.
            let is_simple = count == code.positional
                && code.named_only == 0
                && !code.has_star
                && !code.has_double_star;
            if is_simple {
                let mut slots = Vec::with_capacity(code.slots() + 8);
                slots.extend(frame.stack.drain(place..));
                frame.pop();
                slots.resize_with(code.slots(), || Value::Missing);
                let new = self.frame(&function, slots, None);
                return self.start(&function, new);
            }
        }
        let list = frame.take(count);
        let function = frame.pop();
        self.call(&function, list.into())
    }
}

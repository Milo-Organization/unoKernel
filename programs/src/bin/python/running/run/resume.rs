//! Functions with `yield`, which go on where they stopped.

use super::{Exit, Step};
use crate::reading::code::Op;
use crate::running::machine::Machine;
use crate::values::text::Text;
use crate::values::value::{Generator, Outcome, Value};
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

impl Machine {
    /// Lets a generator go on until it has something.
    pub fn resume(&self, generator: &Rc<Generator>, sent: Outcome) -> Outcome<Step> {
        if generator.is_running.get() {
            return Err(self.value_error("generator already executing"));
        }
        let Some(mut frame) = generator.frame.borrow_mut().take() else {
            sent?;
            return Ok(Step::Returned(Value::None));
        };
        let sent = if generator.has_started.replace(true) {
            // Something that goes wrong is for the inner one first.
            let waits = matches!(frame.code.ops.get(frame.at), Some(Op::YieldFrom));
            match sent {
                Err(error) if waits => {
                    generator.is_running.set(true);
                    let inner = frame.top().clone();
                    let result = self.deeper(|| self.pass_to(&inner, Err(error)));
                    generator.is_running.set(false);
                    match result {
                        Ok(Step::Yielded(value)) => {
                            *generator.frame.borrow_mut() = Some(frame);
                            return Ok(Step::Yielded(value));
                        }
                        Ok(Step::Returned(value)) => {
                            frame.pop();
                            frame.at += 1;
                            Some(Ok(value))
                        }
                        Err(error) => {
                            frame.at += 1;
                            Some(Err(error))
                        }
                    }
                }
                sent => Some(sent),
            }
        } else {
            match sent {
                Ok(value) if value.is_none() => None,
                Ok(_) => {
                    generator.has_started.set(false);
                    *generator.frame.borrow_mut() = Some(frame);
                    let message = "can't send non-None value to a just-started generator";
                    return Err(self.type_error(message));
                }
                Err(error) => {
                    frame.at = 1;
                    Some(Err(error))
                }
            }
        };
        generator.is_running.set(true);
        let result = self.deeper(|| self.run(&mut frame, sent));
        generator.is_running.set(false);
        match result {
            Ok(Exit::Yield(value)) => {
                *generator.frame.borrow_mut() = Some(frame);
                Ok(Step::Yielded(value))
            }
            Ok(Exit::Return(value)) => Ok(Step::Returned(value)),
            Err(error) if self.is_error(&error, "StopIteration") => {
                let new = self.error("RuntimeError", "generator raised StopIteration");
                if let Value::Instance(instance) = &new {
                    instance.set_field(&self.names.cause, error);
                }
                Err(new)
            }
            Err(error) => Err(error),
        }
    }

    /// For `yield from`: gives something to the inner iterator.
    pub(super) fn pass_to(&self, inner: &Value, sent: Outcome) -> Outcome<Step> {
        if let Value::Generator(generator) = inner {
            return self.resume(generator, sent);
        }
        let sent = match sent {
            Ok(sent) => sent,
            Err(error) => {
                if let Some(throw) = self.find_attribute(inner, &self.text("throw"))? {
                    return self.call_with(&throw, vec![error]).map(Step::Yielded);
                }
                return Err(error);
            }
        };
        let result = if sent.is_none() {
            match self.next_or_stop(inner) {
                Ok(value) => return Ok(Step::Yielded(value)),
                Err(error) => error,
            }
        } else {
            match self.call_method(inner, "send", vec![sent]) {
                Ok(value) => return Ok(Step::Yielded(value)),
                Err(error) => error,
            }
        };
        if self.is_error(&result, "StopIteration") {
            return Ok(Step::Returned(self.stop_value(&result)));
        }
        Err(result)
    }

    /// What a generator returned.
    pub fn stop_value(&self, error: &Value) -> Value {
        if let Value::Instance(error) = error
            && let Some(Value::Tuple(arguments)) = error.field(&self.names.args)
            && let Some(first) = arguments.first()
        {
            return first.clone();
        }
        Value::None
    }

    /// The values of some keys as a tuple, or `None` if one of them is not there.
    pub(super) fn values_of(&self, object: &Value, keys: &Value) -> Outcome {
        let Value::Dict(dict) = object.plain() else {
            return Ok(Value::None);
        };
        let mut values = Vec::new();
        for key in self.collect(keys)? {
            match self.look_up(&dict, &key)? {
                Some(value) => values.push(value),
                None => return Ok(Value::None),
            }
        }
        Ok(Value::tuple(values))
    }

    /// Finds an attribute. It also counts as missing if code said so.
    pub fn find_or_none(&self, object: &Value, name: &Rc<Text>) -> Outcome<Option<Value>> {
        match self.find_attribute(object, name) {
            Err(error) if self.is_error(&error, "AttributeError") => Ok(None),
            other => other,
        }
    }
}

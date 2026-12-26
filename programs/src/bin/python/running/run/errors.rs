//! What happens after an error.

use crate::reading::code::{Code, Op};
use crate::running::machine::Machine;
use crate::values::text::Text;
use crate::values::value::{Given, Outcome, Trace, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::vec::Vec;

impl Machine {
    /// Remembers where an exception came through.
    #[cold]
    pub(super) fn note(&self, error: &Value, code: &Rc<Code>, at: usize) {
        let Value::Instance(instance) = error else {
            return;
        };
        let mut trace = instance.trace.borrow_mut();
        if trace.is_empty()
            && let Some(context) = self.handled.borrow().last()
            && !context.is(error)
        {
            let mut fields = instance.fields.borrow_mut();
            if fields.text(&self.names.context).is_none() {
                fields.set_text(&self.names.context, context.clone());
            }
        }
        if let Some(Op::PassOn | Op::RaiseAgain) = code.ops.get(at) {
            return;
        }
        trace.push(Trace {
            file: code.file.clone(),
            line: code.line_at(at),
            name: code.name.clone(),
        });
    }

    /// Whether an exception is of a class, or of one in a tuple.
    pub(super) fn fits_error(&self, error: &Value, class: &Value) -> Outcome<bool> {
        match class {
            Value::Class(class) if class.comes_from(&self.types.base_exception) => {
                Ok(self.class_of(error).comes_from(class))
            }
            Value::Tuple(all) => {
                for class in &**all {
                    if self.fits_error(error, class)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => Err(self.type_error(
                "catching classes that do not inherit from BaseException is not allowed",
            )),
        }
    }

    /// Something that a program raises can also be a class.
    pub fn to_error(&self, value: Value) -> Outcome {
        let value = match &value {
            Value::Class(class) if class.comes_from(&self.types.base_exception) => {
                self.construct(class, Given::default())?
            }
            _ => value,
        };
        if !self.class_of(&value).comes_from(&self.types.base_exception) {
            return Err(self.type_error("exceptions must derive from BaseException"));
        }
        Ok(value)
    }

    pub(super) fn enter_with(&self, value: &Value) -> Outcome<(Value, Value)> {
        let class = self.class_of(value);
        let find = |name: &Rc<Text>| match class.find(name) {
            Some(function) => self.bind(&function, value),
            None => {
                let name = name.as_str();
                let class = class.name.as_str();
                Err(self.type_error(format!(
                    "'{class}' object does not support the context manager protocol (missed {name} method)"
                )))
            }
        };
        let enter = find(&self.names.enter)?;
        let exit = find(&self.names.exit)?;
        let entered = self.call_with(&enter, Vec::new())?;
        Ok((exit, entered))
    }
}

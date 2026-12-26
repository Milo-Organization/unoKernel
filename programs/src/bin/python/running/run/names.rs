//! Finds the values of names, and changes them.

use super::Frame;
use crate::reading::code::Code;
use crate::running::machine::Machine;
use crate::values::dict::{Dict, SharedDict};
use crate::values::text::Text;
use crate::values::value::{Outcome, Value};
use alloc::format;
use alloc::rc::Rc;
use core::cell::RefCell;

impl Machine {
    #[cold]
    pub(super) fn no_local(&self, name: &Rc<Text>) -> Value {
        let name = name.as_str();
        self.error(
            "UnboundLocalError",
            format!(
                "cannot access local variable '{name}' where it is not associated with a value"
            ),
        )
    }

    #[cold]
    pub(super) fn no_name(&self, name: &Rc<Text>) -> Value {
        self.error(
            "NameError",
            format!("name '{}' is not defined", name.as_str()),
        )
    }

    pub(super) fn global(&self, frame: &Frame, name: &Rc<Text>) -> Outcome {
        if let Some(value) = frame.globals.borrow().text(name) {
            return Ok(value.clone());
        }
        if let Some(value) = self.builtins.borrow().text(name) {
            return Ok(value.clone());
        }
        if let "bytearray" | "complex" = name.as_str() {
            // These are written in Python, and few programs need them.
            let module = self.text(&format!("_{}", name.as_str()));
            let module = self.import(&module, &frame.globals, true)?;
            let class = self.attribute(&module, name)?;
            self.builtins.borrow_mut().set_text(name, class.clone());
            return Ok(class);
        }
        Err(self.no_name(name))
    }

    pub(super) fn cell(&self, frame: &Frame, code: &Code, cell: u32) -> Outcome {
        let cell = cell as usize;
        let value = frame.cells[cell].borrow().clone();
        if value.is_missing() {
            let own = code.cells.get(cell);
            return Err(match own {
                Some(name) => self.no_local(name),
                None => {
                    let name = code.free_names[cell - code.cells.len()].as_str();
                    self.error(
                        "NameError",
                        format!(
                            "cannot access free variable '{name}' where it is not associated with a value in enclosing scope"
                        ),
                    )
                }
            });
        }
        Ok(value)
    }

    pub(super) fn locals(&self, frame: &Frame, code: &Code) -> SharedDict {
        if let Some(names) = &frame.names {
            return names.clone();
        }
        if code.locals.is_empty() && code.name.as_str() == "<module>" {
            return frame.globals.clone();
        }
        let mut names = Dict::new();
        for (name, value) in code.locals.iter().zip(&frame.stack) {
            if !value.is_missing() {
                names.set_text(name, value.clone());
            }
        }
        for (name, cell) in code.cells.iter().chain(&code.free_names).zip(&frame.cells) {
            let value = cell.borrow();
            if !value.is_missing() {
                names.set_text(name, value.clone());
            }
        }
        names.shared()
    }

    /// Adds arguments with names, which must not be there yet.
    pub(super) fn merge_named(
        &self,
        all: &SharedDict,
        value: &Value,
        function: &Value,
    ) -> Outcome<()> {
        let more = RefCell::new(Dict::new());
        if !matches!(value.plain(), Value::Dict(_))
            && self.find_attribute(value, &self.names.keys)?.is_none()
        {
            let name = self.type_name(value);
            return Err(self.type_error(format!("Value after ** must be a mapping, not {name}")));
        }
        self.merge(&more, value)?;
        for (name, value) in more.borrow().iter() {
            let Value::Text(name) = name else {
                return Err(self.type_error("keywords must be strings"));
            };
            if all.borrow().find_text(name).is_some() {
                let name = name.as_str();
                let function = match function {
                    Value::Function(function) => function.code.full_name.as_str(),
                    Value::Class(class) => class.name.as_str(),
                    _ => "function",
                };
                let message =
                    format!("{function}() got multiple values for keyword argument '{name}'");
                return Err(self.type_error(message));
            }
            all.borrow_mut().set_text(name, value.clone());
        }
        Ok(())
    }
}

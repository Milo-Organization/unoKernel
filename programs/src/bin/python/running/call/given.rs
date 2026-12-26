//! What a function gets, and finding the places for it.

use crate::running::machine::Machine;
use crate::values::text::Text;
use crate::values::value::{Given, Outcome, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

impl From<Vec<Value>> for Given {
    fn from(list: Vec<Value>) -> Self {
        Self {
            list,
            named: Vec::new(),
        }
    }
}

impl Given {
    /// Takes the first argument, which is the object of a method.
    pub fn this(&mut self) -> Value {
        if self.list.is_empty() {
            return Value::Missing;
        }
        self.list.remove(0)
    }

    /// Puts arguments in the order of their names. The ones after `needed` can be
    /// missing.
    pub fn fixed<const N: usize>(
        self,
        machine: &Machine,
        function: &str,
        names: [&str; N],
        needed: usize,
    ) -> Outcome<[Value; N]> {
        let mut values = [const { Value::Missing }; N];
        let count = self.list.len();
        if count > N {
            let message = match N {
                0 => format!("{function}() takes no arguments ({count} given)"),
                1 if needed == 1 => {
                    format!("{function}() takes exactly one argument ({count} given)")
                }
                1 => format!("{function} expected at most 1 argument, got {count}"),
                _ => format!("{function} expected at most {N} arguments, got {count}"),
            };
            return Err(machine.type_error(message));
        }
        for (place, value) in self.list.into_iter().enumerate() {
            values[place] = value;
        }
        for (name, value) in self.named {
            let Some(place) = names.iter().position(|one| *one == name.as_str()) else {
                let name = name.as_str();
                let message = format!("{function}() got an unexpected keyword argument '{name}'");
                return Err(machine.type_error(message));
            };
            if !values[place].is_missing() {
                let name = name.as_str();
                let message = format!("{function}() got multiple values for argument '{name}'");
                return Err(machine.type_error(message));
            }
            values[place] = value;
        }
        if let Some(place) = values[..needed].iter().position(Value::is_missing) {
            let message = if N == 1 {
                format!("{function}() takes exactly one argument (0 given)")
            } else if count == 0 {
                let plural = if needed == 1 { "" } else { "s" };
                format!("{function} expected at least {needed} argument{plural}, got 0")
            } else {
                let name = names[place];
                format!(
                    "{function}() missing required argument '{name}' (pos {})",
                    place + 1
                )
            };
            return Err(machine.type_error(message));
        }
        Ok(values)
    }

    /// Takes one argument out that has a name.
    pub fn named(&mut self, name: &str) -> Option<Value> {
        let place = self
            .named
            .iter()
            .position(|(one, _)| one.as_str() == name)?;
        Some(self.named.remove(place).1)
    }

    /// Fails if there are more arguments with names.
    pub fn no_names(&self, machine: &Machine, function: &str) -> Outcome<()> {
        match self.named.first() {
            Some((name, _)) => {
                let name = name.as_str();
                let message = format!("{function}() got an unexpected keyword argument '{name}'");
                Err(machine.type_error(message))
            }
            None => Ok(()),
        }
    }
}

/// Puts names in a sentence, like `'a', 'b', and 'c'`.
pub(super) fn listed(names: &[&Rc<Text>]) -> String {
    let quoted = |name: &&Rc<Text>| format!("'{}'", name.as_str());
    match names {
        [] => String::new(),
        [one] => quoted(one),
        [one, two] => format!("{} and {}", quoted(one), quoted(two)),
        [first @ .., last] => {
            let first: Vec<String> = first.iter().map(quoted).collect();
            format!("{}, and {}", first.join(", "), quoted(last))
        }
    }
}

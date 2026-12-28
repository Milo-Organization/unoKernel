//! Texts of the app. The class for them has an array of 16-bit units.

use super::class::{Class, Field};
use super::object::Object;
use super::threads::Thread;
use super::{Outcome, machine};
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;

/// Where the units are in the object for a text. The class always has that field.
fn units_field(class: &'static Class) -> &'static Field {
    let field = class.fields.iter().find(|field| field.name == "units");
    field.expect("this is our own class")
}

pub fn units(text: Object) -> &'static [Cell<u16>] {
    let offset = units_field(machine().known().text).offset;
    text.get::<Object>(offset).items()
}

pub fn read(text: Object) -> String {
    let units = units(text).iter().map(Cell::get);
    let letters = char::decode_utf16(units);
    letters
        .map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

pub fn read_units(text: Object) -> Vec<u16> {
    units(text).iter().map(Cell::get).collect()
}

impl Thread {
    pub fn new_text(&self, text: &str) -> Outcome<Object> {
        self.new_units(&text.encode_utf16().collect::<Vec<_>>())
    }

    pub fn new_units(&self, units: &[u16]) -> Outcome<Object> {
        let known = machine().known();
        let array = self.make_array(known.letters, units.len())?;
        array.with_items::<u16, _>(|items| items.copy_from_slice(units));
        let text = self.new_object(known.text)?;
        text.set(units_field(known.text).offset, array);
        Ok(text)
    }

    /// The one object for a text that code has in it.
    pub fn shared_text(&self, units: Vec<u16>) -> Outcome<Object> {
        let texts = &machine().texts;
        if let Some(&text) = texts.borrow().get(&units) {
            return Ok(text);
        }
        let text = self.new_units(&units)?;
        texts.borrow_mut().insert(units, text);
        Ok(text)
    }
}

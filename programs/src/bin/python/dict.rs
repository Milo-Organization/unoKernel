//! Dictionaries that keep the order in which their keys came. Sets use them as well.

use super::text::Text;
use super::value::Value;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

/// Up to this many keys, looking at all of them is faster than a table.
const FEW: usize = 8;
const EMPTY: u32 = u32::MAX;

struct Entry {
    hash: u64,
    /// `Missing` if it was taken out.
    key: Value,
    value: Value,
}

#[derive(Default)]
pub struct Dict {
    entries: Vec<Entry>,
    /// The places of entries, by their hash. There is none for a few entries.
    table: Vec<u32>,
    count: usize,
}

pub type SharedDict = Rc<RefCell<Dict>>;

/// A key can need the code of a program to compare it. That cannot happen while someone
/// else uses the dictionary, so this is for the caller.
pub struct Unsure;

impl Dict {
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
            table: Vec::new(),
            count: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn slot(&self, hash: u64) -> usize {
        // The table has a power of two as its size.
        let shift = 64 - self.table.len().trailing_zeros();
        (hash.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> shift) as usize
    }

    /// The entries that a hash can stand for, one after the other. Starts with zero for
    /// `step`, which goes up.
    pub fn candidate(&self, hash: u64, step: &mut usize) -> Option<(usize, &Value)> {
        if self.table.is_empty() {
            while let Some(entry) = self.entries.get(*step) {
                *step += 1;
                if entry.hash == hash && !entry.key.is_missing() {
                    return Some((*step - 1, &entry.key));
                }
            }
            return None;
        }
        let mask = self.table.len() - 1;
        let start = self.slot(hash);
        loop {
            let place = self.table[(start + *step) & mask];
            if place == EMPTY {
                return None;
            }
            *step += 1;
            let entry = &self.entries[place as usize];
            if entry.hash == hash && !entry.key.is_missing() {
                return Some((place as usize, &entry.key));
            }
        }
    }

    /// Finds a key that is easy to compare.
    pub fn find(&self, hash: u64, key: &Value) -> Result<Option<usize>, Unsure> {
        let mut step = 0;
        while let Some((place, other)) = self.candidate(hash, &mut step) {
            match other.is_same(key) {
                Some(true) => return Ok(Some(place)),
                Some(false) => {}
                None => return Err(Unsure),
            }
        }
        Ok(None)
    }

    pub fn find_text(&self, key: &Rc<Text>) -> Option<usize> {
        let hash = key.hash();
        let mut step = 0;
        while let Some((place, other)) = self.candidate(hash, &mut step) {
            if let Value::Text(other) = other
                && (Rc::ptr_eq(other, key) || other == key)
            {
                return Some(place);
            }
        }
        None
    }

    pub fn text(&self, key: &Rc<Text>) -> Option<&Value> {
        self.find_text(key).map(|place| &self.entries[place].value)
    }

    pub fn set_text(&mut self, key: &Rc<Text>, value: Value) {
        match self.find_text(key) {
            Some(place) => self.entries[place].value = value,
            None => self.insert(key.hash(), Value::Text(key.clone()), value),
        }
    }

    pub fn remove_text(&mut self, key: &Rc<Text>) -> Option<Value> {
        let place = self.find_text(key)?;
        self.remove(place).map(|(_, value)| value)
    }

    pub fn value(&self, place: usize) -> Option<&Value> {
        self.entries.get(place).map(|entry| &entry.value)
    }

    pub fn set(&mut self, place: usize, value: Value) -> Value {
        core::mem::replace(&mut self.entries[place].value, value)
    }

    /// Adds a key that is not there yet.
    pub fn insert(&mut self, hash: u64, key: Value, value: Value) {
        if self.entries.len() >= FEW && self.entries.len() * 3 >= self.table.len() * 2 {
            self.make_room();
        }
        let place = self.entries.len();
        self.entries.push(Entry { hash, key, value });
        self.count += 1;
        if !self.table.is_empty() {
            self.enter(place);
        }
    }

    fn enter(&mut self, place: usize) {
        let mask = self.table.len() - 1;
        let mut slot = self.slot(self.entries[place].hash);
        while self.table[slot] != EMPTY {
            slot = (slot + 1) & mask;
        }
        self.table[slot] = place as u32;
    }

    /// Forgets the entries that were taken out, and makes a bigger table.
    fn make_room(&mut self) {
        self.entries.retain(|entry| !entry.key.is_missing());
        let size = (self.count * 3).max(16).next_power_of_two();
        self.table.clear();
        self.table.resize(size, EMPTY);
        for place in 0..self.entries.len() {
            self.enter(place);
        }
    }

    pub fn remove(&mut self, place: usize) -> Option<(Value, Value)> {
        let entry = self.entries.get_mut(place)?;
        if entry.key.is_missing() {
            return None;
        }
        let key = core::mem::replace(&mut entry.key, Value::Missing);
        let value = core::mem::replace(&mut entry.value, Value::Missing);
        self.count -= 1;
        if self.count == 0 {
            self.entries.clear();
            self.table = vec![];
        }
        Some((key, value))
    }

    /// The first entry at this place or after it, and the place after that.
    pub fn next(&self, place: usize) -> Option<(usize, &Value, &Value)> {
        let mut place = place;
        loop {
            let entry = self.entries.get(place)?;
            place += 1;
            if !entry.key.is_missing() {
                return Some((place, &entry.key, &entry.value));
            }
        }
    }

    pub fn last(&self) -> Option<usize> {
        self.entries
            .iter()
            .rposition(|entry| !entry.key.is_missing())
    }

    pub fn first(&self) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| !entry.key.is_missing())
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&Value, &Value)> {
        let entries = self.entries.iter();
        entries
            .filter(|entry| !entry.key.is_missing())
            .map(|entry| (&entry.key, &entry.value))
    }

    /// Also has the hash of each key.
    pub fn hashed(&self) -> impl Iterator<Item = (u64, &Value, &Value)> {
        let entries = self.entries.iter();
        entries
            .filter(|entry| !entry.key.is_missing())
            .map(|entry| (entry.hash, &entry.key, &entry.value))
    }

    pub fn copied(&self) -> Self {
        let mut copy = Self::new();
        for (hash, key, value) in self.hashed() {
            copy.insert(hash, key.clone(), value.clone());
        }
        copy
    }

    pub fn shared(self) -> SharedDict {
        Rc::new(RefCell::new(self))
    }
}

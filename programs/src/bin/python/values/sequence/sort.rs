//! Puts things in order.

use crate::running::machine::Machine;
use crate::values::value::{Outcome, Value};
use alloc::vec;
use alloc::vec::Vec;

/// The one from the standard library wants an order that makes sense, but what a program
/// does need not. It only compares later ones with earlier ones, like Python.
pub(super) fn merge_sort<T: Clone>(items: &mut Vec<T>, is_less: &mut impl FnMut(&T, &T) -> bool) {
    let count = items.len();
    // Short pieces first, by putting each item in its place.
    const SHORT: usize = 16;
    for start in (0..count).step_by(SHORT) {
        for place in start + 1..(start + SHORT).min(count) {
            let mut at = place;
            while at > start && is_less(&items[at], &items[at - 1]) {
                items.swap(at, at - 1);
                at -= 1;
            }
        }
    }
    let mut size = SHORT;
    while size < count {
        let mut result = Vec::with_capacity(count);
        for start in (0..count).step_by(size * 2) {
            let middle = (start + size).min(count);
            let end = (start + size * 2).min(count);
            let (mut left, mut right) = (start, middle);
            while left < middle && right < end {
                if is_less(&items[right], &items[left]) {
                    result.push(items[right].clone());
                    right += 1;
                } else {
                    result.push(items[left].clone());
                    left += 1;
                }
            }
            result.extend_from_slice(&items[left..middle]);
            result.extend_from_slice(&items[right..end]);
        }
        *items = result;
        size *= 2;
    }
}

impl Machine {
    /// Sorts values, by what `key` makes of them.
    pub fn sort(&self, values: Vec<Value>, key: &Value, is_reversed: bool) -> Outcome<Vec<Value>> {
        let mut pairs = Vec::with_capacity(values.len());
        for value in values {
            let key = if key.is_none() {
                Value::Missing
            } else {
                self.call_with(key, vec![value.clone()])?
            };
            pairs.push((key, value));
        }
        // Equal ones keep their order, also when it goes backwards.
        if is_reversed {
            pairs.reverse();
        }
        let mut failed = None;
        let has_key = !key.is_none();
        let mut is_less = |left: &(Value, Value), right: &(Value, Value)| {
            if failed.is_some() {
                return false;
            }
            let (left, right) = if has_key {
                (&left.0, &right.0)
            } else {
                (&left.1, &right.1)
            };
            self.is_less(left, right).unwrap_or_else(|error| {
                failed = Some(error);
                false
            })
        };
        merge_sort(&mut pairs, &mut is_less);
        if let Some(error) = failed {
            return Err(error);
        }
        if is_reversed {
            pairs.reverse();
        }
        Ok(pairs.into_iter().map(|(_, value)| value).collect())
    }
}

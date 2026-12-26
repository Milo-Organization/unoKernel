//! Random numbers, which are the same as those of Python if a program sets a seed. That
//! needs the generator that is called "Mersenne Twister".

use crate::running::machine::Machine;
use crate::values::big::Big;
use crate::values::types::Entry;
use crate::values::value::{Outcome, Value};
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

const SIZE: usize = 624;
const MIDDLE: usize = 397;

pub struct Generator {
    state: [u32; SIZE],
    place: usize,
}

impl Generator {
    fn from_number(seed: u32) -> Self {
        let mut state = [seed; SIZE];
        for place in 1..SIZE {
            let before = state[place - 1];
            state[place] = (before ^ before >> 30)
                .wrapping_mul(1_812_433_253)
                .wrapping_add(place as u32);
        }
        Self { state, place: SIZE }
    }

    fn from_numbers(seeds: &[u32]) -> Self {
        let mut generator = Self::from_number(19_650_218);
        let state = &mut generator.state;
        let (mut place, mut seed) = (1, 0);
        let mut step = |state: &mut [u32; SIZE], factor: u32, add: u32, is_less: bool| {
            let before = state[place - 1];
            let mixed = state[place] ^ (before ^ before >> 30).wrapping_mul(factor);
            state[place] = if is_less {
                mixed.wrapping_sub(place as u32)
            } else {
                mixed.wrapping_add(add)
            };
            place += 1;
            if place >= SIZE {
                state[0] = state[SIZE - 1];
                place = 1;
            }
        };
        for _ in 0..SIZE.max(seeds.len()) {
            step(
                state,
                1_664_525,
                seeds[seed].wrapping_add(seed as u32),
                false,
            );
            seed = (seed + 1) % seeds.len();
        }
        for _ in 0..SIZE - 1 {
            step(state, 1_566_083_941, 0, true);
        }
        state[0] = 0x8000_0000;
        generator
    }

    fn next(&mut self) -> u32 {
        if self.place >= SIZE {
            let state = &mut self.state;
            for place in 0..SIZE {
                let both = state[place] & 0x8000_0000 | state[(place + 1) % SIZE] & 0x7FFF_FFFF;
                let odd = if both & 1 == 1 { 0x9908_B0DF } else { 0 };
                state[place] = state[(place + MIDDLE) % SIZE] ^ both >> 1 ^ odd;
            }
            self.place = 0;
        }
        let mut number = self.state[self.place];
        self.place += 1;
        number ^= number >> 11;
        number ^= number << 7 & 0x9D2C_5680;
        number ^= number << 15 & 0xEFC6_0000;
        number ^ number >> 18
    }
}

fn generator(machine: &Machine, value: &Value) -> Outcome<Rc<RefCell<Generator>>> {
    if let Value::Opaque(any) = value
        && let Ok(generator) = any.clone().downcast::<RefCell<Generator>>()
    {
        return Ok(generator);
    }
    Err(machine.type_error("this is no generator"))
}

pub const FUNCTIONS: &[Entry] = &[
    ("new", |m, g| {
        let [seed] = g.fixed(m, "new", ["seed"], 1)?;
        let seed = m.big(&seed)?.absolute();
        let bytes = seed
            .bytes(seed.bits().div_ceil(32).max(1) * 4, false)
            .unwrap_or(vec![0; 4]);
        let chunks = bytes.chunks(4);
        let seeds: Vec<u32> = chunks
            .map(|part| {
                part.iter()
                    .rev()
                    .fold(0, |all, &byte| all << 8 | u32::from(byte))
            })
            .collect();
        Ok(Value::Opaque(Rc::new(RefCell::new(
            Generator::from_numbers(&seeds),
        ))))
    }),
    ("random", |m, g| {
        let [own] = g.fixed(m, "random", ["generator"], 1)?;
        let generator = generator(m, &own)?;
        let mut generator = generator.borrow_mut();
        let (high, low) = (generator.next() >> 5, generator.next() >> 6);
        let number = f64::from(high) * 67_108_864.0 + f64::from(low);
        Ok((number / 9_007_199_254_740_992.0).into())
    }),
    ("bits", |m, g| {
        let [own, count] = g.fixed(m, "bits", ["generator", "count"], 2)?;
        let generator = generator(m, &own)?;
        let mut generator = generator.borrow_mut();
        let count = m.index(&count)?;
        if count < 0 {
            return Err(m.value_error("number of bits must be non-negative"));
        }
        let mut bytes = Vec::new();
        let mut left = count as u32;
        while left > 0 {
            let number = generator.next();
            let number = if left < 32 {
                number >> (32 - left)
            } else {
                number
            };
            bytes.extend_from_slice(&number.to_le_bytes());
            left = left.saturating_sub(32);
        }
        Ok(Big::from_bytes(&bytes, false).into())
    }),
    ("state", |m, g| {
        let [own] = g.fixed(m, "state", ["generator"], 1)?;
        let generator = generator(m, &own)?;
        let generator = generator.borrow();
        let numbers = generator
            .state
            .iter()
            .map(|&number| Value::Int(number.into()));
        Ok(Value::tuple(
            numbers.chain([generator.place.into()]).collect(),
        ))
    }),
    ("restore", |m, g| {
        let [state] = g.fixed(m, "restore", ["state"], 1)?;
        let numbers = m.collect(&state)?;
        if numbers.len() != SIZE + 1 {
            return Err(m.value_error("state vector is the wrong size"));
        }
        let mut generator = Generator::from_number(0);
        for (own, number) in generator.state.iter_mut().zip(&numbers) {
            *own = m.index(number)? as u32;
        }
        generator.place = m.index(&numbers[SIZE])? as usize;
        Ok(Value::Opaque(Rc::new(RefCell::new(generator))))
    }),
    // Numbers that nobody can guess.
    ("secret", |m, g| {
        let [count] = g.fixed(m, "secret", ["count"], 1)?;
        let mut bytes = vec![0; m.index(&count)?.max(0) as usize];
        for part in bytes.chunks_mut(256) {
            uno::fill_with_random(part);
        }
        Ok(Value::bytes(bytes))
    }),
];

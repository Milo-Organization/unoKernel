//! Counts to a number, twice per second. Start a few to see them take turns.

#![no_std]
#![no_main]

uno::program!(main);

fn main(argument: &str) {
    let end: u32 = argument.parse().unwrap_or(5);
    for number in 1..=end {
        uno::println!("{number} of {end}");
        uno::sleep(500);
    }
}

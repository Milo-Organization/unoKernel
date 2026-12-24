//! Says hello.

#![no_std]
#![no_main]

uno::program!(main);

fn main(argument: &str) {
    let name = if argument.is_empty() {
        "world"
    } else {
        argument
    };
    uno::println!("Hello, {name}! This is a program that runs on unoKernel.");
}

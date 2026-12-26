//! What both unoKernel and the library for programs need, so that it is there only
//! once. Nothing here uses the hardware or makes system calls.

#![no_std]

pub mod abi;
pub mod aes;
pub mod calendar;
pub mod checksum;
pub mod font;
pub mod hash;
pub mod png;

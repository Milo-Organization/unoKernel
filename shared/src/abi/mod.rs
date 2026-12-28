//! What the kernel and programs agree on. Both of them compile this file.
//!
//! A program makes a system call with the `syscall` instruction. The number of
//! the call goes in `rax`, and its arguments in `rdi`, `rsi`, `rdx` and `r10`.
//! The result comes back in `rax`, where a negative number is an `Error`. The
//! CPU overwrites `rcx` and `r11`, and all other registers stay as they are.
//!
//! A program starts at its entry point with the address of its argument in
//! `rdi`, and the length of that in `rsi`. Its stack is set up as if the entry
//! point had been called like any other function.

mod calls;
mod device;
mod error;
mod files;
mod input;
mod network;
mod programs;
mod users;
pub use calls::*;
pub use device::{
    BatteryInfo, InstallPlace, MOST_CLOCK_SHIFT, POWER_SAMPLES, PowerInfo, PowerSample, PowerSaver,
};
pub use error::Error;
pub use files::{BLOCK_SIZE, END, FileInfo, MAX_NAME, MAX_PATH, Transfer};
pub use input::{KeyEvent, Mouse, Picture};
pub use network::{MAX_MESSAGE, TUNNEL_PACKET, TunnelInfo, WifiInfo};
pub use programs::{Ending, FOREVER, PAGE_SIZE, Source, StartInfo, TaskInfo, access};
pub use users::{
    AccountInfo, LimitInfo, MAX_ACCOUNT_NAME, MAX_PASSWORD, NOBODY, Question, account, limits,
    rights,
};

//! Small things that the whole kernel needs.

// Only Wi-Fi needs these.
#[cfg(feature = "self-test")]
pub mod aes;
pub mod checksum;
pub mod png;
#[cfg(feature = "self-test")]
pub mod sha1;
pub mod sync;
pub mod text;

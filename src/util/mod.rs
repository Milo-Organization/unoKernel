//! Small things that the whole kernel needs.

// Only Wi-Fi needs these.
pub mod aes;
pub mod calendar;
pub mod checksum;
#[allow(dead_code, reason = "programs need more of it")]
#[path = "../../programs/src/tls/hash.rs"]
pub mod hash;
pub mod png;
pub mod random;
pub mod sha1;
pub mod sync;
pub mod text;

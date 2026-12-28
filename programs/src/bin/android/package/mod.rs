//! Reads the files that Android apps come in.
//!
//! - `zip` finds the files in an APK, and `inflate` unpacks them.
//! - `pool` has the texts of packed files.
//! - `xml` reads the manifest and layouts, which are XML in a packed form.
//! - `resources` finds texts, colors, sizes and pictures by their numbers.
//! - `dex` reads the code.

pub mod bytes;
pub mod dex;
pub mod inflate;
pub mod pool;
pub mod resources;
pub mod xml;
pub mod zip;

pub type Result<T> = core::result::Result<T, &'static str>;

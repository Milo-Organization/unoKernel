//! The methods of the basic classes that are written in here.
//!
//! - `lang` has what belongs to objects, classes, threads and the system.
//! - `text` works with texts, letters and numbers as texts.
//! - `letters` measures text.
//! - `math` has the functions for numbers.
//! - `resources` has the texts, styles and pictures of apps.
//! - `screen` has the window.
//! - `reflection` uses fields and methods by their names.
//! - `drawing` draws shapes, pictures and text.
//! - `files` reads and writes files.
//! - `install` looks into apps before they get installed.

mod drawing;
mod files;
mod install;
mod lang;
mod letters;
mod math;
mod reflection;
mod resources;
mod screen;
mod text;

use files::byte_array;
pub use files::read as read_file;
pub use resources::{Package, Packages};
pub use screen::Screen;

use crate::machine::object::Object;
use crate::machine::{Native, Outcome};

/// Finds the code for a method. The class is given like "java/lang/Object".
pub fn find(class: &str, name: &str) -> Option<Native> {
    let modules = [
        lang::find,
        text::find,
        math::find,
        reflection::find,
        files::find,
        drawing::find,
        letters::find,
        screen::find,
        resources::find,
        install::find,
    ];
    modules.iter().find_map(|find| find(class, name))
}

// What methods return, in the form that registers have.

fn nothing() -> Outcome {
    Ok(0)
}

fn int(value: i32) -> Outcome {
    Ok((value as u32).into())
}

fn flag(value: bool) -> Outcome {
    Ok(value.into())
}

fn long(value: i64) -> Outcome {
    Ok(value as u64)
}

fn float(value: f32) -> Outcome {
    Ok(value.to_bits().into())
}

fn double(value: f64) -> Outcome {
    Ok(value.to_bits())
}

fn object(value: Object) -> Outcome {
    Ok(value.0.into())
}

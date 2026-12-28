//! Errors that code of the app can catch.

use super::class::Method;
use super::object::{NULL, Object};
use super::threads::Thread;
use super::{Outcome, Thrown, machine};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The most calls that an error remembers.
const MOST_CALLS: usize = 200;

/// Makes an error of a class such as "java/lang/Error".
pub fn error(thread: &Thread, class: &str, message: &str) -> Thrown {
    let machine = machine();
    let found = machine.class(thread, &format!("L{class};"));
    let class = match found {
        Ok(class) => class,
        Err(thrown) => return thrown,
    };
    if let Err(thrown) = thread.prepare(class) {
        return thrown;
    }
    let made = thread.new_object(class);
    let Ok(object) = made else {
        return no_memory(thread);
    };
    if !message.is_empty()
        && let Ok(text) = thread.new_text(message)
    {
        set(object, "message", "Ljava/lang/String;", text);
    }
    remember_calls(thread, object);
    Thrown(object)
}

/// The same as a result, which is what most callers need.
pub fn throw<T>(thread: &Thread, class: &str, message: &str) -> Outcome<T> {
    Err(error(thread, class, message))
}

/// There is an object for this from the start, as making one would need memory.
fn no_memory(thread: &Thread) -> Thrown {
    let _ = thread;
    let kept = machine().kept.borrow();
    Thrown(kept.first().copied().unwrap_or(NULL))
}

/// Without memory, not even the error can be made.
pub fn out_of_memory(thread: &Thread) -> Thrown {
    no_memory(thread)
}

/// Makes the error for later, when there is still memory.
pub fn prepare(thread: &Thread) {
    let error = error(
        thread,
        "java/lang/OutOfMemoryError",
        "there is no memory left",
    );
    machine().kept.borrow_mut().insert(0, error.0);
}

fn set(object: Object, name: &str, kind: &str, value: Object) {
    if let Some(field) = machine().known().throwable.find_field(name, kind) {
        object.set(field.offset, value);
    }
}

pub fn get(error: Object, name: &str, kind: &str) -> Object {
    let field = machine().known().throwable.find_field(name, kind);
    field.map_or(NULL, |field| error.get(field.offset))
}

/// Writes down where the thread is, as pairs of a method and a place in its code.
pub fn remember_calls(thread: &Thread, error: Object) {
    let frames = thread.frames.borrow();
    // The constructors of the error itself say nothing.
    let is_own = |method: &Method| method.name == "<init>" && error.class().is_a(method.class());
    let calls = frames.iter().rev().skip_while(|frame| is_own(frame.method));
    let mut numbers = Vec::new();
    for frame in calls.take(MOST_CALLS) {
        numbers.extend([frame.short_method(), frame.pc.get() as u32]);
    }
    drop(frames);
    if let Ok(array) = thread.new_array("[I", numbers.len()) {
        array.with_items::<u32, _>(|items| items.copy_from_slice(&numbers));
        set(error, "calls", "[I", array);
    }
}

/// The methods that `remember_calls` wrote down.
pub fn calls(error: Object) -> Vec<(&'static Method, u32)> {
    let Some(array) = get(error, "calls", "[I").some() else {
        return Vec::new();
    };
    let numbers: Vec<u32> = array.items::<u32>().iter().map(|item| item.get()).collect();
    let pairs = numbers.as_chunks::<2>().0.iter();
    pairs
        .map(|&[method, place]| {
            // SAFETY: only `remember_calls` writes there. The methods stay.
            let method = unsafe { &*(super::object::lengthen(method) as *const Method) };
            (method, place)
        })
        .collect()
}

/// What to tell a person about an error, with the calls that led to it.
pub fn describe(mut error: Object) -> String {
    let mut text = String::new();
    for depth in 0..5 {
        if depth > 0 {
            text.push_str("caused by ");
        }
        text.push_str(&error.class().full_name());
        if let Some(message) = get(error, "message", "Ljava/lang/String;").some() {
            text.push_str(": ");
            text.push_str(&super::text::read(message));
        }
        text.push('\n');
        for (method, place) in calls(error).into_iter().take(25) {
            let class = method.class().full_name();
            text.push_str(&format!("    at {class}.{} ({place})\n", method.name));
        }
        match get(error, "cause", "Ljava/lang/Throwable;").some() {
            Some(cause) if cause != error => error = cause,
            _ => break,
        }
    }
    text
}

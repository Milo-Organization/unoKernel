//! Runs Android apps.
//!
//! `android app.apk` opens an app in a window of its own. The kernel starts this by
//! itself for every file that is an app. `android manage` shows which apps are
//! installed, and `android manage app.apk` installs one. `android file.dex Name` runs the `main` of a
//! class instead, which is good for tests.
//!
//! - `package` reads the files that apps come in.
//! - `machine` runs their code.
//! - `natives` has the parts of the basic classes that are written in Rust. The rest of
//!   the classes is in `programs/android`, written in Java.

#![no_std]
#![no_main]

extern crate alloc;

mod machine;
mod natives;
mod package;

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use machine::object::Object;
use machine::threads::Thread;
use machine::{Outcome, errors, machine as get_machine};
use natives::Package;
use package::dex::Dex;
use uno::users;

#[global_allocator]
static HEAP: uno::Heap = uno::Heap::new();

uno::program!(main);

/// The basic classes and what apps find on every device, as `tools/make-android.py`
/// packs them.
static SYSTEM: &[u8] = include_bytes!("../../../assets/android.apk");

fn main(argument: &str) {
    if let Err(problem) = run(argument) {
        uno::println!("{problem}");
        uno::exit(1);
    }
}

fn run(argument: &str) -> Result<(), String> {
    let machine = get_machine();
    machine.lock.take();
    let system = Package::new(SYSTEM)?;
    machine.add_code(Dex::new(system.archive.read("classes.dex")?.into_owned())?)?;
    let system: &'static Package = Box::leak(Box::new(system));
    machine.packages.all.borrow_mut().push(system);
    let read = |path: &str| {
        natives::read_file(path).ok_or_else(|| alloc::format!("There is no app at {path}."))
    };
    let result = if let Some((path, name)) = argument.split_once(".dex ") {
        machine.add_code(Dex::new(read(&alloc::format!("{path}.dex"))?)?)?;
        start(name.trim(), &[])
    } else {
        let folder = alloc::format!("{}/Apps", users::home().as_str());
        match argument.strip_prefix("manage") {
            Some(path) if path.is_empty() || path.starts_with(' ') => {
                let path = path.trim();
                if !path.is_empty() {
                    let app = Package::new(read(path)?.leak())?;
                    machine
                        .packages
                        .all
                        .borrow_mut()
                        .push(Box::leak(Box::new(app)));
                }
                start("uno.App", &[path, &folder, "manage"])
            }
            _ => {
                let path = argument.trim();
                add_app(read(path)?.leak())?;
                start("uno.App", &[path, &folder])
            }
        }
    };
    result.map_err(|thrown| errors::describe(thrown.0))
}

/// Adds what is in the file of an app. Its code can be in several parts.
fn add_app(file: &'static [u8]) -> package::Result<()> {
    let machine = get_machine();
    let app: &'static Package = Box::leak(Box::new(Package::new(file)?));
    for dex in app.code() {
        machine.add_code(dex?)?;
    }
    machine.packages.all.borrow_mut().push(app);
    Ok(())
}

/// Runs `main` of a class.
fn start(name: &str, words: &[&str]) -> Outcome<()> {
    let thread = &Thread::new(true);
    let machine = get_machine();
    machine.start(thread)?;
    make_thread_object(thread)?;
    let class = machine.class(thread, &alloc::format!("L{};", name.replace('.', "/")))?;
    thread.prepare(class)?;
    let Some(method) = class.find_method("main", "([Ljava/lang/String;)V") else {
        return errors::throw(thread, "java/lang/NoSuchMethodError", "main");
    };
    let array = thread.new_array("[Ljava/lang/String;", words.len())?;
    for (place, word) in words.iter().enumerate() {
        let word = thread.new_text(word)?;
        array.with_items::<u32, _>(|items| items[place] = word.0);
    }
    thread.call(method, &[array.0])?;
    Ok(())
}

/// The first thread was not started by the app, but it needs an object too.
fn make_thread_object(thread: &Thread) -> Outcome<()> {
    let class = get_machine().class(thread, "Ljava/lang/Thread;")?;
    let object = thread.new_object(class)?;
    thread.object.set(object);
    thread.prepare(class)?;
    let method = class
        .own_method("prepareMain", "()V")
        .expect("this is our own class");
    let arguments: Vec<u32> = [object].map(|Object(number)| number).into();
    thread.call(method, &arguments)?;
    Ok(())
}

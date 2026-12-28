//! What `uno.Shelf` needs to install apps.

use super::{Package, flag, int};
use crate::machine::{Native, machine, text};
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use uno::channels::Offer;

/// Where the classes are that come with every device.
const BASIC: [&str; 6] = [
    "Landroid/",
    "Ljava/",
    "Ljavax/",
    "Ldalvik/",
    "Lorg/json/",
    "Lorg/xmlpull/",
];

/// How much of the name of a package fits into the name of an offer.
const LONGEST_CLAIM: usize = 60;

pub fn find(class: &str, name: &str) -> Option<Native> {
    if class != "uno/Shelf" {
        return None;
    }
    let native: Native = match name {
        "save" => |thread, args| {
            let path = text::read(args.object(0));
            let is_saved = |app: &Package| super::files::write(&path, app.data);
            // Only the manager installs apps. The apps themselves can find this too.
            let app = new_app().filter(|_| !super::files::is_confined());
            flag(app.is_some_and(|app| thread.waiting(|| is_saved(app))))
        },
        "claim" => |_, args| {
            // The end of a very long name still says which app it is.
            let name = text::read(args.object(0));
            let end = &name[name.len().saturating_sub(LONGEST_CLAIM)..];
            let offer = Offer::new(&format!("app.{end}"));
            let is_open = offer == Err(uno::Error::AlreadyInUse);
            // The name belongs to this program until it ends.
            core::mem::forget(offer);
            flag(!is_open)
        },
        "missing" => |_, _| int(new_app().map_or(0, missing) as i32),
        "hasMachineCode" => |_, _| {
            let is_code = |name: &str| name.starts_with("lib/") && name.ends_with(".so");
            flag(new_app().is_some_and(|app| app.archive.names().any(is_code)))
        },
        _ => return None,
    };
    Some(native)
}

fn new_app() -> Option<&'static Package> {
    machine().packages.all.borrow().get(1).copied()
}

/// Counts the basic classes that the code of an app mentions, but nobody has.
fn missing(app: &Package) -> usize {
    let code: Vec<_> = app.code().filter_map(Result::ok).collect();
    let names = |place: usize| {
        let dex = &code[place];
        (0..dex.type_count() as u32).filter_map(|kind| dex.type_name(kind).ok())
    };
    // Notes about the code itself are for other tools.
    let is_note = |name: &str| name.starts_with("Ldalvik/annotation/");
    let is_basic =
        |name: &String| BASIC.iter().any(|start| name.starts_with(start)) && !is_note(name);
    let mut wanted: BTreeSet<String> = (0..code.len())
        .flat_map(names)
        .map(|name| name.trim_start_matches('[').into())
        .filter(is_basic)
        .collect();
    for dex in &code {
        for class in dex.classes().filter_map(Result::ok) {
            if let Ok(name) = dex.type_name(class.kind) {
                wanted.remove(&name);
            }
        }
    }
    let is_missing = |name: &&String| !machine().has_class(name);
    wanted.iter().filter(is_missing).count()
}

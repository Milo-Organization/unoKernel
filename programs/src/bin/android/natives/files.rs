//! Files, for `java.io.Disk`. An app cannot get to those of the user or of other apps.

use super::{flag, long, nothing, object};
use crate::machine::object::{NULL, Object};
use crate::machine::threads::{Args, Thread};
use crate::machine::{Native, Outcome, text};
use alloc::string::String;
use alloc::vec::Vec;
use uno::files;
use uno::sync::Mutex;

/// The only files that an app gets to see.
struct Own {
    /// The folder for what it saves, and everything in there.
    folder: String,
    /// The app itself, which it can only read.
    app: String,
}

/// There are no bounds until the runtime knows the app, and never for the manager.
static OWN: Mutex<Option<Own>> = Mutex::new(None);

/// Whether all of this program is an app that nobody has to trust.
pub fn is_confined() -> bool {
    OWN.lock().is_some()
}

/// Whether the app may use a path.
fn may_use(path: &str, is_change: bool) -> bool {
    let own = OWN.lock();
    let Some(own) = &*own else {
        return true;
    };
    if path == own.app {
        return !is_change;
    }
    let inside = path.strip_prefix(own.folder.as_str());
    inside.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        && !path.split('/').any(|name| name == "..")
}

/// The path in an argument, if the app may use it.
fn path(args: &Args, place: usize, is_change: bool) -> Option<String> {
    let path = text::read(args.object(place));
    may_use(&path, is_change).then_some(path)
}

pub fn find(class: &str, name: &str) -> Option<Native> {
    let native: Native = match (class, name) {
        ("uno/Shelf", "confine") => |_, args| {
            let mut own = OWN.lock();
            if own.is_none() {
                let [folder, app] = [0, 1].map(|place| text::read(args.object(place)));
                if let Some((above, _)) = folder.rsplit_once('/') {
                    let _ = files::make_folder(above);
                }
                let _ = files::make_folder(&folder);
                *own = Some(Own { folder, app });
            }
            nothing()
        },
        ("java/io/Disk", "read") => |thread, args| {
            let Some(path) = path(&args, 0, false) else {
                return object(NULL);
            };
            match thread.waiting(|| read(&path)) {
                Some(bytes) => object(byte_array(thread, &bytes)?),
                None => object(NULL),
            }
        },
        ("java/io/Disk", "write") => |thread, args| {
            let Some(path) = path(&args, 0, true) else {
                return flag(false);
            };
            let count = args.int(2) as usize;
            let bytes = args
                .object(1)
                .with_items::<u8, _>(|items| items[..count].to_vec());
            flag(thread.waiting(|| write(&path, &bytes)))
        },
        ("java/io/Disk", "describe") => |_, args| {
            let path = path(&args, 0, false);
            let Some(Ok(info)) = path.map(|path| files::describe(&path)) else {
                return nothing();
            };
            long(match args.int(1) {
                0 if info.is_folder() => 2,
                0 => 1,
                1 => info.size as i64,
                _ => info.changed as i64 * 1000,
            })
        },
        ("java/io/Disk", "list") => list,
        ("java/io/Disk", "makeFolder") => |_, args| {
            flag(path(&args, 0, true).is_some_and(|path| files::make_folder(&path).is_ok()))
        },
        ("java/io/Disk", "remove") => {
            |_, args| flag(path(&args, 0, true).is_some_and(|path| files::remove(&path).is_ok()))
        }
        ("java/io/Disk", "move") => |_, args| {
            let paths = path(&args, 0, true).zip(path(&args, 1, true));
            flag(paths.is_some_and(|(from, to)| files::move_to(&from, &to).is_ok()))
        },
        _ => return None,
    };
    Some(native)
}

/// All bytes of a file.
pub fn read(path: &str) -> Option<Vec<u8>> {
    let info = files::describe(path)
        .ok()
        .filter(|info| !info.is_folder())?;
    let mut bytes = alloc::vec![0; info.size as usize];
    let mut done = 0;
    while done < bytes.len() {
        match files::read(path, done as u64, &mut bytes[done..]) {
            Ok(0) => break,
            Ok(count) => done += count,
            Err(_) => return None,
        }
    }
    bytes.truncate(done);
    Some(bytes)
}

/// Writes a file so that the old one stays if something goes wrong.
pub fn write(path: &str, bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return files::write(path, bytes).is_ok();
    }
    let new = alloc::format!("{path}.new");
    let is_written = files::write(&new, bytes).is_ok();
    if is_written {
        let _ = files::remove(path);
        return files::move_to(&new, path).is_ok();
    }
    let _ = files::remove(&new);
    false
}

pub fn byte_array(thread: &Thread, bytes: &[u8]) -> Outcome<Object> {
    let array = thread.new_array("[B", bytes.len())?;
    array.with_items::<u8, _>(|items| items.copy_from_slice(bytes));
    Ok(array)
}

fn list(thread: &Thread, args: Args) -> Outcome {
    let names: Vec<String> = path(&args, 0, false).map_or(Vec::new(), |path| {
        let infos = files::list(&path).map_while(Result::ok);
        infos.map(|info| info.name().into()).collect()
    });
    let array = thread.new_array("[Ljava/lang/String;", names.len())?;
    for (item, name) in array.items::<Object>().iter().zip(names) {
        item.set(thread.new_text(&name)?);
    }
    object(array)
}

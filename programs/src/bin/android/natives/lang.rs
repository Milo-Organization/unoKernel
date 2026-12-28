//! Objects, classes, threads, and the system.

use super::{flag, int, long, nothing, object};
use crate::machine::class::{Class, Kind, flags};
use crate::machine::errors::{self, throw};
use crate::machine::load::class_of;
use crate::machine::object::{NULL, Object};
use crate::machine::threads::{Args, Thread, WANTS_CLEANING};
use crate::machine::{Native, Outcome, machine, text};
use alloc::string::String;
use core::sync::atomic::{AtomicU64, Ordering};

pub fn find(class: &str, name: &str) -> Option<Native> {
    let native: Native = match (class, name) {
        ("java/lang/Object", "getClass") => {
            |thread, args| object(thread.class_object(args.object(0).class())?)
        }
        ("java/lang/Object", "hashCode") | ("java/lang/System", "identityHashCode") => {
            |_, args| int(hash(args.object(0)))
        }
        ("java/lang/Object", "clone") => copy,
        ("java/lang/Object", "notify") => |thread, args| {
            thread.notify(args.object(0), false)?;
            nothing()
        },
        ("java/lang/Object", "notifyAll") => |thread, args| {
            thread.notify(args.object(0), true)?;
            nothing()
        },
        ("java/lang/Object", "waitFor") => |thread, args| {
            thread.wait_for(args.object(0), args.long(1).max(0) as u64)?;
            nothing()
        },
        ("java/lang/Class", name) => return find_for_classes(name),
        ("java/lang/Thread", name) => return find_for_threads(name),
        ("java/lang/Throwable", "rememberCalls") => |thread, args| {
            errors::remember_calls(thread, args.object(0));
            nothing()
        },
        ("java/lang/Throwable", "readCalls") => read_calls,
        ("java/lang/Throwable", "describe") => {
            |thread, args| object(thread.new_text(&errors::describe(args.object(0)))?)
        }
        ("java/lang/System", "print") => |_, args| {
            let bytes = args.object(0).items::<u8>();
            let (start, count) = (args.int(1) as usize, args.int(2) as usize);
            let bytes = bytes.iter().skip(start).take(count);
            let bytes: alloc::vec::Vec<u8> = bytes.map(|byte| byte.get()).collect();
            uno::print!("{}", String::from_utf8_lossy(&bytes));
            nothing()
        },
        ("java/lang/System", "arraycopy") => copy_items,
        ("java/lang/System", "currentTimeMillis") => |_, _| long(now() as i64),
        ("java/lang/System", "nanoTime") => |_, _| long(uno::uptime() as i64 * 1_000_000),
        ("java/lang/System", "gc") => |_, _| {
            WANTS_CLEANING.store(true, Ordering::Relaxed);
            nothing()
        },
        ("java/lang/System", "exit") => |_, args| uno::exit(args.int(0) as u8 as _),
        ("java/lang/Runtime", "availableProcessors") => |_, _| int(4),
        ("java/lang/Runtime", "freeMemory") => |_, _| {
            let heap = machine().heap.borrow();
            long(heap.limit.saturating_sub(heap.new) as i64)
        },
        ("java/lang/Runtime", "totalMemory") => |_, _| {
            let heap = machine().heap.borrow();
            long((heap.used + heap.limit) as i64)
        },
        ("java/lang/Runtime", "maxMemory") => |_, _| long(machine().heap.borrow().most as i64),
        // The clock of the system shows the time here already.
        ("java/util/TimeZone", "systemShift") => |_, _| int(0),
        ("java/security/SecureRandom", "next") => {
            |_, args| int((uno::random_number() as u32 >> (32 - args.int(1).clamp(1, 32))) as i32)
        }
        _ => return None,
    };
    Some(native)
}

/// Milliseconds since the start of 1970.
pub fn now() -> u64 {
    static START: AtomicU64 = AtomicU64::new(0);
    if START.load(Ordering::Relaxed) == 0 {
        let start = uno::time().unwrap_or(0) * 1000;
        START.store(start.saturating_sub(uno::uptime()), Ordering::Relaxed);
    }
    START.load(Ordering::Relaxed) + uno::uptime()
}

/// Objects never move, so their address says which one it is.
fn hash(object: Object) -> i32 {
    (object.0.wrapping_mul(0x9E37_79B1) >> 4) as i32
}

fn copy(thread: &Thread, args: Args) -> Outcome {
    let from = args.object(0);
    let class = from.class();
    if let Kind::Array(_) = class.kind {
        let to = thread.make_array(class, from.length())?;
        from.copy_items(0, to, 0, from.length());
        return object(to);
    }
    let cloneable = machine().class(thread, "Ljava/lang/Cloneable;")?;
    if !class.is_a(cloneable) {
        return throw(
            thread,
            "java/lang/CloneNotSupportedException",
            &class.full_name(),
        );
    }
    let to = thread.new_object(class)?;
    from.copy_fields(to);
    object(to)
}

fn copy_items(thread: &Thread, args: Args) -> Outcome {
    let (from, to) = (args.object(0), args.object(2));
    if from.is_null() || to.is_null() {
        return throw(
            thread,
            "java/lang/NullPointerException",
            "there is no array",
        );
    }
    let (Kind::Array(own), Kind::Array(wanted)) = (from.class().kind, to.class().kind) else {
        return throw(thread, "java/lang/ArrayStoreException", "this is no array");
    };
    let (start, place, count) = (args.int(1), args.int(3), args.int(4));
    let fits = |start: i32, array: Object| {
        start >= 0 && count >= 0 && start as usize + count as usize <= array.length()
    };
    if !fits(start, from) || !fits(place, to) {
        let message = alloc::format!(
            "src.length={} srcPos={start} dst.length={} dstPos={place} length={count}",
            from.length(),
            to.length()
        );
        return throw(thread, "java/lang/ArrayIndexOutOfBoundsException", &message);
    }
    let (start, place, count) = (start as usize, place as usize, count as usize);
    if own.is_primitive() || wanted.is_primitive() {
        if !own.is_same(wanted) {
            return throw(
                thread,
                "java/lang/ArrayStoreException",
                "the arrays are different",
            );
        }
    } else if !own.is_a(wanted) {
        // Every single item has to be right for the other array.
        for item in &from.items::<Object>()[start..start + count] {
            let item = item.get();
            if !item.is_null() && !item.class().is_a(wanted) {
                let name = item.class().full_name();
                return throw(thread, "java/lang/ArrayStoreException", &name);
            }
        }
    }
    from.copy_items(start, to, place, count);
    nothing()
}

fn read_calls(thread: &Thread, args: Args) -> Outcome {
    let calls = errors::calls(args.object(0));
    let class = machine().class(thread, "Ljava/lang/StackTraceElement;")?;
    let array = thread.new_array("[Ljava/lang/StackTraceElement;", calls.len())?;
    let field = |name, kind| {
        class
            .find_field(name, kind)
            .expect("this is our own class")
            .offset
    };
    let text = "Ljava/lang/String;";
    for ((method, place), item) in calls.into_iter().zip(array.items::<Object>()) {
        let call = thread.new_object(class)?;
        item.set(call);
        call.set(
            field("type", text),
            thread.new_text(&method.class().full_name())?,
        );
        call.set(field("method", text), thread.new_text(method.name)?);
        call.set(field("line", "I"), place);
    }
    object(array)
}

fn find_for_classes(name: &str) -> Option<Native> {
    let native: Native = match name {
        "primitive" => |thread, args| {
            let letter = [args.int(0) as u8];
            let class = machine().class(thread, core::str::from_utf8(&letter).unwrap_or("V"))?;
            object(thread.class_object(class)?)
        },
        "getName" => |thread, args| object(thread.new_text(&class_of(args.object(0)).full_name())?),
        "getSuperclass" => |thread, args| {
            let class = class_of(args.object(0));
            match class.parent.filter(|_| !class.is_interface()) {
                Some(parent) => object(thread.class_object(parent)?),
                None => object(NULL),
            }
        },
        "getInterfaces" => |thread, args| {
            object(class_array(
                thread,
                &class_of(args.object(0)).own_interfaces,
            )?)
        },
        "getComponentType" => |thread, args| match class_of(args.object(0)).kind {
            Kind::Array(item) => object(thread.class_object(item)?),
            _ => object(NULL),
        },
        "getModifiers" => {
            |_, args| int((class_of(args.object(0)).flags & 0xFFFF & !flags::SYNCHRONIZED) as i32)
        }
        "isPrimitive" => |_, args| flag(class_of(args.object(0)).is_primitive()),
        "isInstance" => |_, args| {
            let class = class_of(args.object(0));
            flag(
                args.object(1)
                    .some()
                    .is_some_and(|object| object.class().is_a(class)),
            )
        },
        "isAssignableFrom" => |thread, args| {
            let Some(other) = args.object(1).some() else {
                return throw(thread, "java/lang/NullPointerException", "");
            };
            flag(class_of(other).is_a(class_of(args.object(0))))
        },
        "find" => find_class,
        _ => return super::reflection::find("java/lang/Class", name),
    };
    Some(native)
}

fn find_class(thread: &Thread, args: Args) -> Outcome {
    let Some(name) = args.object(0).some() else {
        return throw(thread, "java/lang/NullPointerException", "there is no name");
    };
    let name = text::read(name).replace('.', "/");
    let name = if name.starts_with('[') {
        name
    } else {
        alloc::format!("L{name};")
    };
    let item = name.trim_start_matches('[');
    if !(item.len() == 1 && name.len() > 1) && !machine().has_class(item) {
        return object(NULL);
    }
    let class = machine().class(thread, &name)?;
    if args.flag(1) {
        thread.prepare(class)?;
    }
    object(thread.class_object(class)?)
}

/// An array of the objects that stand for classes.
pub fn class_array(thread: &Thread, classes: &[&'static Class]) -> Outcome<Object> {
    let array = thread.new_array("[Ljava/lang/Class;", classes.len())?;
    for (item, class) in array.items::<Object>().iter().zip(classes) {
        item.set(thread.class_object(class)?);
    }
    Ok(array)
}

fn find_for_threads(name: &str) -> Option<Native> {
    let native: Native = match name {
        "currentThread" => |thread, _| object(thread.object.get()),
        "sleep" => |thread, args| {
            thread.sleep(args.long(0).max(0) as u64)?;
            nothing()
        },
        "yield" => |thread, _| {
            thread.waiting(|| uno::sleep(0));
            nothing()
        },
        "start" => |thread, args| {
            thread.start(args.object(0))?;
            nothing()
        },
        "interrupt" => |_, args| {
            if let Some(thread) = Thread::by_object(args.object(0)) {
                thread.interrupt();
            }
            nothing()
        },
        "isInterrupted" => |_, args| {
            let Some(thread) = Thread::by_object(args.object(0)) else {
                return flag(false);
            };
            let is_interrupted = thread.is_interrupted.get();
            thread.is_interrupted.set(is_interrupted && !args.flag(1));
            flag(is_interrupted)
        },
        "holdsLock" => |thread, args| flag(thread.has(args.object(0))),
        _ => return None,
    };
    Some(native)
}

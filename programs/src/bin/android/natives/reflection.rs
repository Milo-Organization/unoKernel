//! Fields and methods that code uses by their names.

use super::lang::class_array;
use super::{int, nothing, object};
use crate::machine::class::{Class, Field, Kind, Method, flags, is_reference, width_of};
use crate::machine::errors::throw;
use crate::machine::load::class_of;
use crate::machine::object::{NULL, Object, lengthen, shorten};
use crate::machine::threads::{Args, Thread};
use crate::machine::{Native, Outcome, machine};
use alloc::vec::Vec;

pub fn find(class: &str, name: &str) -> Option<Native> {
    let native: Native = match (class, name) {
        ("java/lang/Class", "ownFields") => own_fields,
        ("java/lang/Class", "ownMethods") => |thread, args| own_methods(thread, args, false),
        ("java/lang/Class", "ownConstructors") => |thread, args| own_methods(thread, args, true),
        ("java/lang/reflect/Field", "get") => get_field,
        ("java/lang/reflect/Field", "set") => set_field,
        ("java/lang/reflect/Method", "run") => |thread, args| {
            let method = method_of(args.object(0));
            let on = if method.is(flags::STATIC) {
                NULL
            } else {
                args.object(1)
            };
            if !on.is_null() && !on.class().is_a(method.class()) {
                let message = "the object has no such method";
                return throw(thread, "java/lang/IllegalArgumentException", message);
            }
            thread.prepare(method.class())?;
            call(thread, method, on, args.object(2))
        },
        ("java/lang/reflect/Constructor", "make") => |thread, args| {
            let method = method_of(args.object(0));
            thread.prepare(method.class())?;
            let made = thread.new_object(method.class())?;
            thread.holding(made, || call(thread, method, made, args.object(1)))?;
            object(made)
        },
        ("java/lang/reflect/Array", "newInstance") => |thread, args| {
            let class = class_of(args.object(0));
            let Ok(length) = usize::try_from(args.int(1)) else {
                return throw(thread, "java/lang/NegativeArraySizeException", "");
            };
            object(thread.new_array(&alloc::format!("[{}", class.name), length)?)
        },
        ("java/lang/reflect/Array", "getLength") => {
            |thread, args| int(array(thread, args)?.length() as i32)
        }
        ("java/lang/reflect/Array", "get") => |thread, args| {
            let (array, letter, place) = item(thread, args)?;
            let value = match letter {
                b'Z' | b'B' => array.items::<i8>()[place].get() as u64,
                b'C' => array.items::<u16>()[place].get().into(),
                b'S' => array.items::<i16>()[place].get() as u64,
                b'J' | b'D' => array.items::<u64>()[place].get(),
                _ => array.items::<u32>()[place].get().into(),
            };
            object(wrap(thread, letter, value)?)
        },
        ("java/lang/reflect/Array", "set") => |thread, args| {
            let (array, letter, place) = item(thread, args)?;
            let Kind::Array(kind) = array.class().kind else {
                return nothing();
            };
            let value = unwrap(thread, args.object(2), kind)?;
            match letter {
                b'Z' | b'B' => array.items::<i8>()[place].set(value as i8),
                b'C' | b'S' => array.items::<u16>()[place].set(value as u16),
                b'J' | b'D' => array.items::<u64>()[place].set(value),
                _ => array.items::<u32>()[place].set(value as u32),
            }
            nothing()
        },
        _ => return None,
    };
    Some(native)
}

fn array(thread: &Thread, args: Args) -> Outcome<Object> {
    match args.object(0).some() {
        Some(array) if matches!(array.class().kind, Kind::Array(_)) => Ok(array),
        Some(_) => throw(
            thread,
            "java/lang/IllegalArgumentException",
            "this is no array",
        ),
        None => throw(
            thread,
            "java/lang/NullPointerException",
            "there is no array",
        ),
    }
}

/// An array, the letter for the kind of its items, and a place in it.
fn item(thread: &Thread, args: Args) -> Outcome<(Object, u8, usize)> {
    let array = array(thread, args)?;
    let letter = array.class().name.as_bytes()[1];
    let place = args.int(1) as usize;
    if place >= array.length() {
        let message = alloc::format!("{} of {}", args.int(1), array.length());
        return throw(thread, "java/lang/ArrayIndexOutOfBoundsException", &message);
    }
    Ok((array, letter, place))
}

/// The class that wraps numbers of a kind.
fn wrapper(letter: u8) -> Option<&'static str> {
    Some(match letter {
        b'Z' => "Ljava/lang/Boolean;",
        b'B' => "Ljava/lang/Byte;",
        b'C' => "Ljava/lang/Character;",
        b'S' => "Ljava/lang/Short;",
        b'I' => "Ljava/lang/Integer;",
        b'J' => "Ljava/lang/Long;",
        b'F' => "Ljava/lang/Float;",
        b'D' => "Ljava/lang/Double;",
        _ => return None,
    })
}

/// Makes an object of any value.
pub fn wrap(thread: &Thread, letter: u8, value: u64) -> Outcome<Object> {
    let Some(name) = wrapper(letter) else {
        return Ok(if letter == b'V' {
            NULL
        } else {
            Object(value as u32)
        });
    };
    let class = machine().class(thread, name)?;
    thread.prepare(class)?;
    let kind = core::str::from_utf8(core::slice::from_ref(&letter)).unwrap_or("I");
    let field = class
        .find_field("value", kind)
        .expect("this is our own class");
    let object = thread.new_object(class)?;
    write_field(object, field, value);
    Ok(object)
}

/// Turns an object into a value for a place of this class.
fn unwrap(thread: &Thread, object: Object, wanted: &'static Class) -> Outcome<u64> {
    let wrong = || {
        let message = alloc::format!("this is not of the type {}", wanted.full_name());
        throw(thread, "java/lang/IllegalArgumentException", &message)
    };
    let Kind::Primitive(letter) = wanted.kind else {
        if !object.is_null() && !object.class().is_a(wanted) {
            return wrong();
        }
        return Ok(object.0.into());
    };
    let Some(object) = object.some() else {
        return wrong();
    };
    let kinds = b"ZBCSIJFD";
    let own = kinds
        .iter()
        .copied()
        .find(|&kind| wrapper(kind) == Some(object.class().name));
    let Some(own) = own else { return wrong() };
    let kind = core::str::from_utf8(core::slice::from_ref(&own)).unwrap_or("I");
    let field = object
        .class()
        .find_field("value", kind)
        .expect("this is our own class");
    let value = read_field(object, field);
    if own == letter {
        return Ok(value);
    }
    // Smaller numbers fit where larger ones are wanted.
    let rank = |letter: u8| b"BSIJFD".iter().position(|&kind| kind == letter);
    let can_grow = match (own, letter) {
        (b'C', b'I' | b'J' | b'F' | b'D') => true,
        _ => rank(own)
            .zip(rank(letter))
            .is_some_and(|(own, wanted)| own < wanted),
    };
    if !can_grow {
        return wrong();
    }
    let whole = if own == b'J' {
        value as i64
    } else {
        i64::from(value as u32 as i32)
    };
    let real = if own == b'F' {
        f64::from(f32::from_bits(value as u32))
    } else {
        whole as f64
    };
    Ok(match letter {
        b'D' => real.to_bits(),
        b'F' => (whole as f32).to_bits().into(),
        b'J' => whole as u64,
        _ => (whole as i32 as u32).into(),
    })
}

/// A field of an object, as registers have it.
pub fn read_field(object: Object, field: &Field) -> u64 {
    match field.kind.as_bytes()[0] {
        b'Z' | b'B' => (i32::from(object.get::<i8>(field.offset)) as u32).into(),
        b'C' => object.get::<u16>(field.offset).into(),
        b'S' => (i32::from(object.get::<i16>(field.offset)) as u32).into(),
        b'J' | b'D' => object.get(field.offset),
        _ => object.get::<u32>(field.offset).into(),
    }
}

pub fn write_field(object: Object, field: &Field, value: u64) {
    match field.kind.as_bytes()[0] {
        b'Z' | b'B' => object.set(field.offset, value as u8),
        b'C' | b'S' => object.set(field.offset, value as u16),
        b'J' | b'D' => object.set(field.offset, value),
        _ => object.set(field.offset, value as u32),
    }
}

/// Makes an object that describes a field or method.
fn describe(
    thread: &Thread,
    class: &str,
    number: usize,
    (owner, name, own_flags): (&'static Class, &str, u32),
) -> Outcome<Object> {
    let class = machine().class(thread, class)?;
    let made = thread.new_object(class)?;
    set(
        made,
        "number",
        "I",
        shorten(number).expect("they are near the objects"),
    );
    set(
        made,
        "owner",
        "Ljava/lang/Class;",
        thread.class_object(owner)?.0,
    );
    set(made, "name", "Ljava/lang/String;", thread.new_text(name)?.0);
    set(made, "flags", "I", own_flags);
    Ok(made)
}

fn set(object: Object, name: &str, kind: &str, value: u32) {
    let field = object
        .class()
        .find_field(name, kind)
        .expect("this is our own class");
    object.set(field.offset, value);
}

fn number_of(object: Object) -> usize {
    let field = object
        .class()
        .find_field("number", "I")
        .expect("this is our own class");
    lengthen(object.get(field.offset))
}

fn field_of(object: Object) -> &'static Field {
    // SAFETY: only `own_fields` makes such objects. Fields stay.
    unsafe { &*(number_of(object) as *const Field) }
}

fn method_of(object: Object) -> &'static Method {
    // SAFETY: only `own_methods` makes such objects. Methods stay.
    unsafe { &*(number_of(object) as *const Method) }
}

fn own_fields(thread: &Thread, args: Args) -> Outcome {
    let class = class_of(args.object(0));
    let array = thread.new_array("[Ljava/lang/reflect/Field;", class.fields.len())?;
    for (item, &field) in array.items::<Object>().iter().zip(&class.fields) {
        let about = (class, field.name, field.flags);
        let number = field as *const Field as usize;
        let made = describe(thread, "Ljava/lang/reflect/Field;", number, about)?;
        item.set(made);
        let kind = machine().class(thread, field.kind)?;
        set(
            made,
            "kind",
            "Ljava/lang/Class;",
            thread.class_object(kind)?.0,
        );
    }
    object(array)
}

fn own_methods(thread: &Thread, args: Args, wants_constructors: bool) -> Outcome {
    let class = class_of(args.object(0));
    let kind = if wants_constructors {
        "Ljava/lang/reflect/Constructor;"
    } else {
        "Ljava/lang/reflect/Method;"
    };
    let methods = class.methods.iter().filter(|method| {
        method.name != "<clinit>" && (method.name == "<init>") == wants_constructors
    });
    let methods: Vec<&'static Method> = methods.copied().collect();
    let array = thread.new_array(&alloc::format!("[{kind}"), methods.len())?;
    for (item, method) in array.items::<Object>().iter().zip(methods) {
        let about = (class, method.name, method.flags);
        let made = describe(thread, kind, method as *const Method as usize, about)?;
        item.set(made);
        let (inputs, output) = method.types();
        let mut classes = Vec::new();
        for input in inputs {
            classes.push(machine().class(thread, input)?);
        }
        set(
            made,
            "inputs",
            "[Ljava/lang/Class;",
            class_array(thread, &classes)?.0,
        );
        if !wants_constructors {
            let output = machine().class(thread, output)?;
            set(
                made,
                "output",
                "Ljava/lang/Class;",
                thread.class_object(output)?.0,
            );
        }
    }
    object(array)
}

/// The object that has a field. It is nothing for fields of the class itself.
fn holder(thread: &Thread, field: &Field, object: Object) -> Outcome<Object> {
    thread.prepare(field.class())?;
    if field.is_static() {
        return Ok(NULL);
    }
    let Some(object) = object.some() else {
        return throw(thread, "java/lang/NullPointerException", field.name);
    };
    if !object.class().is_a(field.class()) {
        return throw(thread, "java/lang/IllegalArgumentException", field.name);
    }
    Ok(object)
}

fn get_field(thread: &Thread, args: Args) -> Outcome {
    let field = field_of(args.object(0));
    let value = match holder(thread, field, args.object(1))?.some() {
        Some(holder) => read_field(holder, field),
        None => field.value.get(),
    };
    object(wrap(thread, field.kind.as_bytes()[0], value)?)
}

fn set_field(thread: &Thread, args: Args) -> Outcome {
    let field = field_of(args.object(0));
    let holder = holder(thread, field, args.object(1))?;
    let class = machine().class(thread, field.kind)?;
    let value = unwrap(thread, args.object(2), class)?;
    match holder.some() {
        Some(holder) => write_field(holder, field, value),
        None => field.value.set(value),
    }
    nothing()
}

/// Calls a method with an array of objects, and wraps what it returns.
fn call(thread: &Thread, method: &'static Method, on: Object, values: Object) -> Outcome {
    let (inputs, output) = method.types();
    let mut registers = Vec::new();
    if !method.is(flags::STATIC) {
        registers.push(on.0);
    }
    for (place, input) in inputs.into_iter().enumerate() {
        let value = values.items::<Object>()[place].get();
        let value = unwrap(thread, value, machine().class(thread, input)?)?;
        registers.push(value as u32);
        if width_of(input.as_bytes()[0]) == 2 {
            registers.push((value >> 32) as u32);
        }
    }
    let result = if method.place.is_some() {
        thread.call_on(on, method, &registers[1..])?
    } else {
        thread.call(method, &registers)?
    };
    if is_reference(output) {
        return Ok(result);
    }
    object(wrap(thread, output.as_bytes()[0], result)?)
}

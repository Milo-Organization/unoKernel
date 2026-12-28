//! Measures text, for `uno.Letters`.

use super::drawing::font;
use super::{float, int, nothing};
use crate::machine::object::Object;
use crate::machine::threads::{Args, Thread};
use crate::machine::{Native, Outcome, text};
use alloc::string::String;
use uno::text::{Style, has_right_to_left, levels};

pub fn find(class: &str, name: &str) -> Option<Native> {
    if class != "uno/Letters" {
        return None;
    }
    let native: Native = match name {
        "width" => |_, args| {
            let line = part(args.object(0), args.int(1), args.int(2));
            float(uno::text::width(style(args.int(3), args.int(4)), &line) as f32)
        },
        "advances" => advances,
        "ascent" => |_, args| int(style(args.int(0), args.int(1)).ascent()),
        "height" => |_, args| int(style(args.int(0), args.int(1)).line_height()),
        "levels" => find_levels,
        _ => return None,
    };
    Some(native)
}

fn style(number: i32, size: i32) -> Style {
    Style::new(font(number), size)
}

fn part(whole: Object, start: i32, end: i32) -> String {
    let units = text::units(whole)[start as usize..end as usize].iter();
    let letters = char::decode_utf16(units.map(|unit| unit.get()));
    letters.map(|letter| letter.unwrap_or('\u{FFFD}')).collect()
}

/// How wide each unit of a text is. The second half of a pair has nothing.
fn advances(_: &Thread, args: Args) -> Outcome {
    let (start, end) = (args.int(1), args.int(2));
    let line = part(args.object(0), start, end);
    let places: alloc::vec::Vec<usize> = line
        .chars()
        .scan(args.int(6) as usize, |place, character| {
            let own = *place;
            *place += character.len_utf16();
            Some(own)
        })
        .collect();
    args.object(5).with_items::<f32, _>(|widths| {
        let first = args.int(6) as usize;
        widths[first..first + (end - start) as usize].fill(0.0);
        let style = style(args.int(3), args.int(4));
        uno::text::places(style, &line, &mut |place, left, right, _| {
            widths[places[place]] = (right - left) as f32;
        });
    });
    nothing()
}

/// The direction of each unit of a paragraph: odd levels go from right to left. Returns
/// whether there are any of those.
fn find_levels(_: &Thread, args: Args) -> Outcome {
    let (start, end) = (args.int(1), args.int(2));
    let line = part(args.object(0), start, end);
    let is_mixed = args.flag(3) || has_right_to_left(&line);
    if is_mixed {
        let characters: alloc::vec::Vec<char> = line.chars().collect();
        let mut found = alloc::vec![0; characters.len()];
        levels(&characters, args.flag(3), &mut found);
        args.object(4).with_items::<u8, _>(|all| {
            let mut place = args.int(5) as usize;
            for (character, level) in characters.iter().zip(found) {
                all[place..place + character.len_utf16()].fill(level);
                place += character.len_utf16();
            }
        });
    }
    super::flag(is_mixed)
}

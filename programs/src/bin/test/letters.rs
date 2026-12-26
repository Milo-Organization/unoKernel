//! Letters that are not in the programs, and text in both directions.

use uno::text::{self, Style};
use uno::{Ending, Program, abi};

pub fn test() {
    let size = super::try_call(abi::LETTERS, [0; 4]).expect("there are letters");
    let address = super::try_call(abi::LETTERS, [1, 0, 0, 0]);
    let address = address.expect("programs can read them");
    assert_eq!(super::try_call(abi::LETTERS, [1, 0, 0, 0]), Ok(address));
    assert!(super::try_call(abi::LETTERS, [2, 0, 0, 0]).is_err());
    // SAFETY: the kernel promises that the whole file is there.
    let file = unsafe { core::slice::from_raw_parts(address as *const u8, size as usize) };
    assert_eq!(&file[..4], b"ULET");
    let length = u32::from_le_bytes(file[4..8].try_into().expect("four bytes"));
    assert_eq!(u64::from(length), size);

    let program = Program::start("test", "write-letters").expect("it starts");
    assert_eq!(program.wait(), Ok(Ending::Crashed));

    // What no font has is a box, and those are all equally wide.
    let width = |text: &str| text::width(Style::BODY, text);
    let nothing = width(&"\u{E123}".repeat(40));
    for letters in ["Жд", "ώξ", "漢字", "가나", "שב", "بب"] {
        assert_ne!(width(&letters.repeat(20)), nothing, "{letters}");
    }
    assert_eq!(['a', '字', '\u{301}'].map(text::columns), [1, 2, 0]);

    test_order();
}

/// Characters by where they are, from the left.
fn seen(line: &str, expected: &[usize]) {
    let mut count = 0;
    let mut end = 0;
    text::places(Style::BODY, line, &mut |place, left, right, _| {
        assert_eq!(place, expected[count], "{count} in {line}");
        assert!(left == end && right >= left, "{count} in {line}");
        (count, end) = (count + 1, right);
    });
    assert_eq!(count, expected.len());
    assert_eq!(end, text::width(Style::BODY, line));
}

fn test_order() {
    seen("ab (1)", &[0, 1, 2, 3, 4, 5]);
    seen("a שלם b", &[0, 1, 4, 3, 2, 5, 6]);
    // The digits of a number stay in their order.
    seen("של 12.5", &[3, 4, 5, 6, 2, 1, 0]);
    // Brackets belong to what is in them.
    seen("ש ab (c)", &[2, 3, 4, 5, 6, 7, 1, 0]);

    let line = "שלם";
    let width = text::width(Style::BODY, line);
    assert_eq!(text::cursor(Style::BODY, line, 0), width);
    assert_eq!(text::cursor(Style::BODY, line, 3), 0);
    assert_eq!(text::place_at(Style::BODY, line, -5), 3);
    assert_eq!(text::place_at(Style::BODY, line, width + 5), 0);
    // Letters that join look different from those that stand alone.
    let style = Style::BODY;
    let alone = text::width(style, "ب") * 3;
    assert!(text::width(style, "ببب") < alone);
    // A line that is much too long still gets drawn, but in the order it has.
    let long = "ש".repeat(3000);
    assert_eq!(text::cursor(style, &long, 0), 0);
}

pub fn write() {
    let address = super::try_call(abi::LETTERS, [1, 0, 0, 0]).unwrap_or(0);
    // SAFETY: none of this is safe, which is the point.
    unsafe { (address as *mut u8).write_volatile(1) };
}

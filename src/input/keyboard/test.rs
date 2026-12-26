//! Tests for the keyboard.

use super::{Choice, Decoder, Key, KeyEvent, layouts};

/// The place of a layout in the list of all.
fn place(id: &str) -> usize {
    let mut all = layouts::ALL.iter();
    all.position(|layout| layout.id == id)
        .expect("this one exists")
}

pub fn self_test() {
    let types_with = |id: usize, codes: &[u8], expected: &str| {
        let mut decoder = Decoder::new();
        decoder.layout = id;
        decoder.choice.first = id;
        let keys = codes.iter().filter_map(|&code| decoder.decode(code));
        let mut keys = keys.flat_map(|(accent, input)| {
            let accent = accent.map(Key::Character);
            accent.into_iter().chain(input.key)
        });
        for character in expected.chars() {
            let key = match character {
                '\n' => Key::Enter,
                '\u{8}' => Key::Backspace,
                character => Key::Character(character),
            };
            assert_eq!(keys.next(), Some(key), "in {expected:?}");
        }
        assert_eq!(keys.next(), None, "after {expected:?}");
    };
    let types = |codes: &[u8], expected: &str| types_with(0, codes, expected);
    types(&[0x1E, 0x9E, 0x02, 0x39, 0x1C, 0x0E], "a1 \n\u{8}");
    // Either Shift, and both at once.
    types(&[0x2A, 0x1E, 0x02, 0x36, 0xAA, 0x1E, 0xB6, 0x1E], "A!Aa");
    // Caps Lock, held down for a while, only affects letters.
    types(&[0x3A, 0x3A, 0xBA, 0x1E, 0x02, 0x2A, 0x1E, 0x02], "A1a!");
    types(&[0x3A, 0xBA, 0x3A, 0xBA, 0x1E], "a");
    // Control and Alt type nothing, and neither do arrow keys.
    types(&[0x1D, 0x1E, 0x9D, 0xE0, 0x38, 0x1E, 0xE0, 0xB8, 0x1E], "a");
    types(
        &[0xE0, 0x48, 0xE0, 0xC8, 0x48, 0xE0, 0x35, 0xE0, 0x1C],
        "8/\n",
    );
    // Pause must not leave Control pressed.
    types(&[0xE1, 0x1D, 0x45, 0xE1, 0x9D, 0xC5, 0x1E], "a");
    types(&[0x32, 0x2C, 0x35, 0x28, 0x29, 0x2B, 0x7F], "mz/'`\\");
    // German: letters, with Caps Lock too, a comma, and the right Alt key.
    let german = place("de");
    types_with(german, &[0x15, 0x2C, 0x27, 0x0C, 0x53], "zyöß,");
    types_with(german, &[0x3A, 0xBA, 0x15, 0x27, 0x0C, 0x02], "ZÖß1");
    let codes = [0xE0, 0x38, 0x10, 0x12, 0x1E, 0xE0, 0xB8, 0x10, 0x38, 0x10];
    types_with(german, &codes, "@€q");
    // Accents: with a letter, a space, something else, another one, and a key that
    // types nothing in between.
    types_with(german, &[0x0D, 0x12, 0x12], "ée");
    types_with(german, &[0x29, 0x39, 0x29, 0x2D], "^^x");
    types_with(german, &[0x0D, 0x0D, 0x12], "´´e");
    types_with(german, &[0x2A, 0x0D, 0xAA, 0x8D, 0x1E], "à");
    types_with(german, &[0x0D, 0x0E, 0x12], "\u{8}e");
    // Two letters at once, and a letter without a capital one.
    let arabic = place("arabic");
    types_with(
        arabic,
        &[0x30, 0x2A, 0x30, 0xAA, 0x23],
        "\u{644}\u{627}\u{644}\u{622}\u{627}",
    );
    switching();
    let mut decoder = Decoder::new();
    let mut check = |code, expected: (u16, bool, u8, char), key| {
        let (_, input) = decoder.decode(code).expect("every key counts");
        let KeyEvent {
            code,
            is_pressed,
            held,
            character,
        } = input.event;
        assert_eq!((code, is_pressed, held, character), expected);
        assert_eq!(input.key, key);
        let code = input.event.to_code();
        assert_eq!(KeyEvent::from_code(code), input.event);
    };
    check(0x1D, (0x1D, true, KeyEvent::CONTROL, '\0'), None);
    // Programs that want to know get the letter, and what is held.
    let event = (0x2E, true, KeyEvent::CONTROL, 'c');
    check(0x2E, event, Some(Key::Stop));
    check(0xAE, (0x2E, false, KeyEvent::CONTROL, '\0'), None);
    check(0x9D, (0x1D, false, 0, '\0'), None);
    assert!(decoder.decode(0xE0).is_none());
    let up = KeyEvent::EXTENDED | 0x48;
    let event = |is_pressed| KeyEvent {
        code: up,
        is_pressed,
        held: 0,
        character: '\0',
    };
    assert_eq!(
        decoder.decode(0x48).map(|(_, input)| input.event),
        Some(event(true))
    );
    assert!(decoder.decode(0xE0).is_none());
    assert_eq!(
        decoder.decode(0xC8).map(|(_, input)| input.event),
        Some(event(false))
    );
}

/// Windows and Space go to the next layout.
fn switching() {
    let mut decoder = Decoder::new();
    let (russian, polish) = (place("ru"), place("pl"));
    decoder.choice = Choice {
        first: russian,
        second: Some(polish),
    };
    decoder.layout = russian;
    let mut types = |codes: &[u8]| {
        let mut last = None;
        for &code in codes {
            last = decoder.decode(code).map(|(_, input)| input);
        }
        let input = last.expect("every key counts");
        (input.key, input.event.character)
    };
    let letter = |letter| (Some(Key::Character(letter)), letter);
    assert_eq!(types(&[0x1E]), letter('ф'));
    // Holding Space down does not switch again and again, and types nothing.
    assert_eq!(types(&[0xE0, 0x5B, 0x39, 0x39, 0x39]), (None, '\0'));
    assert_eq!(types(&[0xB9, 0xE0, 0xDB, 0x1E]), letter('a'));
    types(&[0xE0, 0x5B, 0x39, 0xB9, 0xE0, 0xDB]);
    assert_eq!(types(&[0x1E]), letter('ф'));
    // Shortcuts are Latin letters.
    assert_eq!(types(&[0x1D, 0x2E]), (Some(Key::Stop), 'c'));
    assert_eq!(types(&[0x9D, 0x2E]), letter('с'));
}

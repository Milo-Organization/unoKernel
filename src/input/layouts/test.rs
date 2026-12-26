//! Tests for the layouts.

use super::{ACCENTS, ALL, Choice, central, combine, cyrillic, find, others, split, western};

pub fn self_test() {
    for (place, layout) in ALL.iter().enumerate() {
        let id = layout.id;
        assert_eq!(find(id.as_bytes()).first, place);
        assert!(layout.name.len() <= 64);
        let keys = layout.plain.chars().count();
        assert!(matches!(keys, 48 | 49), "{id}");
        assert_eq!(layout.shifted.chars().count(), keys, "{id}");
        for text in [layout.third, layout.fourth] {
            assert!(text.is_empty() || text.chars().count() == keys, "{id}");
        }
        if !layout.has_latin() {
            continue;
        }
        // Nobody can work without these.
        let texts = [layout.plain, layout.shifted, layout.third, layout.fourth];
        let types = |wanted| {
            texts.iter().any(|text| text.contains(wanted))
                || ACCENTS.iter().any(|&(waiting, alone, _)| {
                    alone == wanted && texts.iter().any(|text| text.contains(waiting))
                })
        };
        for wanted in '!'..='~' {
            // The real keyboards do not have these either.
            let is_missing = matches!((id, wanted), ("it", '`' | '~' | '{' | '}'));
            assert!(types(wanted) || is_missing, "{id} has no {wanted}");
        }
    }
    let place = |wanted: &super::Layout| {
        let place = ALL.iter().position(|layout| layout.id == wanted.id);
        place.expect("all of them are in there")
    };
    assert_eq!(find(b"mars"), Choice::DEFAULT);
    let choice = find(b"de\r\nru\r\n");
    let (german, russian) = (place(&western::GERMAN), place(&cyrillic::RUSSIAN));
    assert_eq!((choice.first, choice.second), (german, Some(russian)));
    assert_eq!(choice.after(german), russian);
    assert_eq!(choice.after(russian), german);
    assert_eq!(find(b"de").after(german), german);
    // Latin letters are always there.
    let greek = place(&others::GREEK);
    let choice = find(b"ru\ngr");
    assert_eq!((choice.after(russian), choice.after(greek)), (greek, 0));
    assert_eq!((choice.after(0), choice.latin()), (russian, 0));
    assert_eq!(find(b"ru\npl").latin(), place(&central::POLISH));

    assert_eq!(combine('´', 'e'), Some('é'));
    assert_eq!(combine('ˇ', 'R'), Some('Ř'));
    assert_eq!(combine('΄', 'Ω'), Some('Ώ'));
    assert_eq!(combine('΅', 'Ι'), None);
    assert_eq!(combine('ˮ', ' '), Some('"'));
    assert_eq!(combine('ˆ', 'x'), None);
    assert_eq!(split('ﻻ'), Some(('ل', 'ا')));

    let turkish = &central::TURKISH;
    let types = |code, shift, caps| turkish.character(code, shift, caps, false);
    assert_eq!(
        (types(0x28, false, true), types(0x17, false, true)),
        (Some('İ'), Some('I'))
    );
    assert_eq!(
        others::GEORGIAN.character(0x1E, true, true, false),
        Some('ა')
    );
    assert_eq!(
        others::PERSIAN.character(0x39, true, false, false),
        Some('\u{200C}')
    );
    assert_eq!(
        others::ARMENIAN.character(0x03, true, false, true),
        Some('@')
    );
}

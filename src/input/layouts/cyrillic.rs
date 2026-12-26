//! Layouts with Cyrillic letters.

use super::Layout;

pub static BELARUSIAN: Layout = Layout {
    id: "by",
    name: "Belarusian",
    plain: concat!(
        "ё1234567890-=",
        "йцукенгшўзх'",
        "фывапролджэ\\",
        "\\ячсмітьбю."
    ),
    shifted: concat!(
        "Ё!\"№;%:?*()_+",
        "ЙЦУКЕНГШЎЗХ'",
        "ФЫВАПРОЛДЖЭ/",
        "/ЯЧСМІТЬБЮ,"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static BULGARIAN: Layout = Layout {
    id: "bg",
    name: "Bulgarian",
    plain: concat!(
        "`1234567890-.",
        ",уеишщксдзц;",
        "ьяаожгтнвмч(",
        "\\юйъэфхпрлб"
    ),
    shifted: concat!(
        "~!?+\"%=:/_№ІV",
        "ыУЕИШЩКСДЗЦ§",
        "ЬЯАОЖГТНВМЧ)",
        "|ЮЙЪЭФХПРЛБ"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static BULGARIAN_PHONETIC: Layout = Layout {
    id: "bg-phonetic",
    name: "Bulgarian (phonetic)",
    plain: concat!(
        "ч1234567890-=",
        "явертъуиопшщ",
        "асдфгхйкл;'ю",
        "юзьцжбнм,./"
    ),
    shifted: concat!(
        "Ч!@№$%€§*()_+",
        "ЯВЕРТЪУИОПШЩ",
        "АСДФГХЙКЛ:\"Ю",
        "ЮЗѝЦЖБНМ<>?"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static KAZAKH: Layout = Layout {
    id: "kz",
    name: "Kazakh",
    plain: concat!(
        "(\"әіңғ,.үұқөһ",
        "йцукенгшщзхъ",
        "фывапролджэ\\",
        "\\ячсмитьбю№"
    ),
    shifted: concat!(
        ")!ӘІҢҒ;:ҮҰҚӨҺ",
        "ЙЦУКЕНГШЩЗХЪ",
        "ФЫВАПРОЛДЖЭ/",
        "|ЯЧСМИТЬБЮ?"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static MACEDONIAN: Layout = Layout {
    id: "mk",
    name: "Macedonian",
    plain: concat!(
        "ѝ1234567890-=",
        "љњертѕуиопшѓ",
        "асдфгхјклчќж",
        "ѐзџцвбнм,./"
    ),
    shifted: concat!(
        "Ѝ!„“'%‚‘*()-+",
        "ЉЊЕРТЅУИОПШЃ",
        "АСДФГХЈКЛЧЌЖ",
        "ЀЗЏЦВБНМ;:?"
    ),
    third: concat!(
        " °@#$ ^&…{}—\u{301}",
        "          []",
        "           |",
        "        <>\\"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static RUSSIAN: Layout = Layout {
    id: "ru",
    name: "Russian",
    plain: concat!(
        "ё1234567890-=",
        "йцукенгшщзхъ",
        "фывапролджэ\\",
        "\\ячсмитьбю."
    ),
    shifted: concat!(
        "Ё!\"№;%:?*()_+",
        "ЙЦУКЕНГШЩЗХЪ",
        "ФЫВАПРОЛДЖЭ/",
        "/ЯЧСМИТЬБЮ,"
    ),
    third: concat!(
        "        ₽    ",
        "            ",
        "            ",
        "           "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static SERBIAN: Layout = Layout {
    id: "rs",
    name: "Serbian",
    plain: concat!(
        "`1234567890ʼ+",
        "љњертзуиопшђ",
        "асдфгхјклчћж",
        "<ѕџцвбнм,.-"
    ),
    shifted: concat!(
        "~!\"#$%&/()=?*",
        "ЉЊЕРТЗУИОПШЂ",
        "АСДФГХЈКЛЧЋЖ",
        ">ЅЏЦВБНМ;:_"
    ),
    third: concat!(
        "             ",
        "  €         ",
        "            ",
        "        <> "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static UKRAINIAN: Layout = Layout {
    id: "ua",
    name: "Ukrainian",
    plain: concat!(
        "'1234567890-=",
        "йцукенгшщзхї",
        "фівапролджє\\",
        "ґячсмитьбю."
    ),
    shifted: concat!(
        "₴!\"№;%:?*()_+",
        "ЙЦУКЕНГШЩЗХЇ",
        "ФІВАПРОЛДЖЄ/",
        "ҐЯЧСМИТЬБЮ,"
    ),
    third: concat!(
        "             ",
        "      ґ     ",
        "            ",
        "           "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

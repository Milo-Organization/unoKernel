//! Layouts with alphabets that are neither Latin nor Cyrillic. The texts are in the
//! order of the keys, but where Hebrew and Arabic are next to each other, editors show
//! them from right to left. Marks that go onto other letters are written as numbers.

use super::Layout;

pub static ARABIC: Layout = Layout {
    id: "arabic",
    name: "Arabic",
    plain: concat!(
        "ذ1234567890-=",
        "ضصثقفغعهخحجد",
        "شسيبلاتنمكط\\",
        "\\ئءؤرﻻىةوزظ"
    ),
    shifted: concat!(
        "\u{651}!@#$%^&*)(_+",
        "\u{64E}\u{64B}\u{64F}\u{64C}ﻹإ‘÷×؛<>",
        "\u{650}\u{64D}][ﻷأـ،/:\"|",
        "|~\u{652}}{ﻵآ’,.؟"
    ),
    ..Layout::EMPTY
};

pub static ARMENIAN: Layout = Layout {
    id: "am",
    name: "Armenian",
    plain: concat!(
        "՝էթփձջւևրչճ-ժ",
        "քոեռտըւիօպխծ",
        "ասդֆգհյկլ;՛շ",
        "»զղցվբնմ,․/"
    ),
    shifted: concat!(
        "՜ԷԹՓՁՋՒևՐՉՃ—Ժ",
        "ՔՈԵՌՏԸՒԻՕՊԽԾ",
        "ԱՍԴՖԳՀՅԿԼ։\"Շ",
        "«ԶՂՑՎԲՆՄ<>՞"
    ),
    third: concat!(
        "`1234567890-=",
        "          []",
        "         ;'\\",
        "        ,./"
    ),
    fourth: concat!(
        "~!@#$%^&*()_+",
        "          {}",
        "         :\"|",
        "        <>?"
    ),
    has_comma: true,
};

pub static GEORGIAN: Layout = Layout {
    id: "ge",
    name: "Georgian",
    plain: concat!(
        "„1234567890-=",
        "ქწერტყუიოპ[]",
        "ასდფგჰჯკლ;'~",
        "\\ზხცვბნმ,./"
    ),
    shifted: concat!(
        "“!@#$%^&*()_+",
        " ჭ ღთ     {}",
        " შ    ჟ ₾:\"|",
        " ძ ჩ    <>?"
    ),
    third: concat!(
        "  „“ €  °  —–",
        "  ჱ® ჸ ჲ    ",
        "ჺ  ჶჹჵჷ     ",
        "  ჴ©ჳ ჼ «»჻"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static GREEK: Layout = Layout {
    id: "gr",
    name: "Greek",
    plain: concat!(
        "`1234567890-=",
        ";ςερτυθιοπ[]",
        "ασδφγηξκλ΄'\\",
        "<ζχψωβνμ,./"
    ),
    shifted: concat!(
        "~!@#$%^&*()_+",
        ":΅ΕΡΤΥΘΙΟΠ{}",
        "ΑΣΔΦΓΗΞΚΛ¨\"|",
        ">ΖΧΨΩΒΝΜ<>?"
    ),
    third: concat!(
        "  ²³£§¶ ¤¦°±½",
        "  €® ¥    «»",
        "         ΅ ¬",
        "   ©       "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static HEBREW: Layout = Layout {
    id: "il",
    name: "Hebrew",
    plain: concat!(
        ";1234567890-=",
        "/'קראטוןםפ][",
        "שדגכעיחלךף,\\",
        "\\זסבהנמצתץ."
    ),
    shifted: concat!(
        "~!@#$%^&*)(_+",
        "QWERTYUIOP}{",
        "ASDFGHJKL:\"|",
        "|ZXCVBNM><?"
    ),
    third: concat!(
        "    ₪      \u{5BF} ",
        "  €   װ     ",
        "     ײױ     ",
        "           "
    ),
    ..Layout::EMPTY
};

pub static PERSIAN: Layout = Layout {
    id: "ir",
    name: "Persian",
    plain: concat!(
        "\u{200D}۱۲۳۴۵۶۷۸۹۰-=",
        "ضصثقفغعهخحجچ",
        "شسیبلاتنمکگ\\",
        "\\ظطزرذدپو./"
    ),
    shifted: concat!(
        "\u{200D}!٬٫﷼٪×،*)(ـ+",
        "\u{652}\u{64C}\u{64D}\u{64B}\u{64F}\u{650}\u{64E}\u{651}][}{",
        "ؤئيإأآة»«:؛|",
        "|كطژ\u{670}\u{200C}\u{654}ء><؟"
    ),
    ..Layout::EMPTY
};

pub static THAI: Layout = Layout {
    id: "th",
    name: "Thai",
    plain: concat!(
        "_ๅ/-ภถ\u{E38}\u{E36}คตจขช",
        "ๆไำพะ\u{E31}\u{E35}รนยบล",
        "ฟหกดเ\u{E49}\u{E48}าสวงฃ",
        "ฃผปแอ\u{E34}\u{E37}ทมใฝ"
    ),
    shifted: concat!(
        "%+๑๒๓๔\u{E39}฿๕๖๗๘๙",
        "๐\"ฎฑธ\u{E4D}\u{E4A}ณฯญฐ,",
        "ฤฆฏโฌ\u{E47}\u{E4B}ษศซ.ฅ",
        "ฅ()ฉฮ\u{E3A}\u{E4C}?ฒฬฦ"
    ),
    ..Layout::EMPTY
};

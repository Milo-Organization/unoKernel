//! Layouts for western and northern Europe, and for America.

use super::Layout;

pub static US: Layout = Layout {
    id: "us",
    name: "English (US)",
    plain: concat!(
        "`1234567890-=",
        "qwertyuiop[]",
        "asdfghjkl;'\\",
        "\\zxcvbnm,./"
    ),
    shifted: concat!(
        "~!@#$%^&*()_+",
        "QWERTYUIOP{}",
        "ASDFGHJKL:\"|",
        "|ZXCVBNM<>?"
    ),
    ..Layout::EMPTY
};

pub static US_INTERNATIONAL: Layout = Layout {
    id: "us-international",
    name: "English (US, with accents)",
    plain: concat!(
        "ˋ1234567890-=",
        "qwertyuiop[]",
        "asdfghjkl;ʼ\\",
        "\\zxcvbnm,./"
    ),
    shifted: concat!(
        "˜!@#$%ˆ&*()_+",
        "QWERTYUIOP{}",
        "ASDFGHJKL:ˮ|",
        "|ZXCVBNM<>?"
    ),
    third: concat!(
        " ¡²³¤€¼½¾‘’¥×",
        "äåé®þüúíóö«»",
        "áßð     ø¶ ¬",
        " æ ©  ñµç ¿"
    ),
    ..Layout::EMPTY
};

pub static UK: Layout = Layout {
    id: "uk",
    name: "English (UK)",
    plain: concat!(
        "`1234567890-=",
        "qwertyuiop[]",
        "asdfghjkl;'#",
        "\\zxcvbnm,./"
    ),
    shifted: concat!(
        "¬!\"£$%^&*()_+",
        "QWERTYUIOP{}",
        "ASDFGHJKL:@~",
        "|ZXCVBNM<>?"
    ),
    third: concat!(
        "¦   €        ",
        "  é   úíó   ",
        "á          \\",
        "           "
    ),
    ..Layout::EMPTY
};

pub static DVORAK: Layout = Layout {
    id: "dvorak",
    name: "English (Dvorak)",
    plain: concat!(
        "`1234567890[]",
        "',.pyfgcrl/=",
        "aoeuidhtns-\\",
        "\\;qjkxbmwvz"
    ),
    shifted: concat!(
        "~!@#$%^&*(){}",
        "\"<>PYFGCRL?+",
        "AOEUIDHTNS_|",
        "|:QJKXBMWVZ"
    ),
    ..Layout::EMPTY
};

pub static DANISH: Layout = Layout {
    id: "dk",
    name: "Danish",
    plain: concat!(
        "½1234567890+´",
        "qwertyuiopå¨",
        "asdfghjklæø'",
        "<zxcvbnm,.-"
    ),
    shifted: concat!(
        "§!\"#¤%&/()=?ˋ",
        "QWERTYUIOPÅˆ",
        "ASDFGHJKLÆØ*",
        ">ZXCVBNM;:_"
    ),
    third: concat!(
        "  @£$€ {[]} |",
        "  €        ˜",
        "            ",
        "\\      µ   "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static FRENCH: Layout = Layout {
    id: "fr",
    name: "French",
    plain: concat!(
        "²&é\"'(-è_çà)=",
        "azertyuiopˆ$",
        "qsdfghjklmù*",
        "<wxcvbn,;:!"
    ),
    shifted: concat!(
        " 1234567890°+",
        "AZERTYUIOP¨£",
        "QSDFGHJKLM%µ",
        ">WXCVBN?./§"
    ),
    third: concat!(
        "  ˜#{[|ˋ\\^@]}",
        "  €        ¤",
        "            ",
        "           "
    ),
    ..Layout::EMPTY
};

pub static GERMAN: Layout = Layout {
    id: "de",
    name: "German",
    plain: concat!(
        "ˆ1234567890ß´",
        "qwertzuiopü+",
        "asdfghjklöä#",
        "<yxcvbnm,.-"
    ),
    shifted: concat!(
        "°!\"§$%&/()=?ˋ",
        "QWERTZUIOPÜ*",
        "ASDFGHJKLÖÄ'",
        ">YXCVBNM;:_"
    ),
    third: concat!(
        "  ²³   {[]}\\ ",
        "@ €        ~",
        "            ",
        "|      µ   "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static SWISS_GERMAN: Layout = Layout {
    id: "ch",
    name: "German (Switzerland)",
    plain: concat!(
        "§1234567890'ˆ",
        "qwertzuiopü¨",
        "asdfghjklöä$",
        "<yxcvbnm,.-"
    ),
    shifted: concat!(
        "°+\"*ç%&/()=?ˋ",
        "QWERTZUIOPè!",
        "ASDFGHJKLéà£",
        ">YXCVBNM;:_"
    ),
    third: concat!(
        " ¦@#°§¬|¢  ´˜",
        "  €       []",
        "          {}",
        "\\          "
    ),
    ..Layout::EMPTY
};

pub static ITALIAN: Layout = Layout {
    id: "it",
    name: "Italian",
    plain: concat!(
        "\\1234567890'ì",
        "qwertyuiopè+",
        "asdfghjklòàù",
        "<zxcvbnm,.-"
    ),
    shifted: concat!(
        "|!\"£$%&/()=?^",
        "QWERTYUIOPé*",
        "ASDFGHJKLç°§",
        ">ZXCVBNM;:_"
    ),
    third: concat!(
        "     €       ",
        "  €       []",
        "         @# ",
        "           "
    ),
    ..Layout::EMPTY
};

pub static NORWEGIAN: Layout = Layout {
    id: "no",
    name: "Norwegian",
    plain: concat!(
        "|1234567890+\\",
        "qwertyuiopå¨",
        "asdfghjkløæ'",
        "<zxcvbnm,.-"
    ),
    shifted: concat!(
        "§!\"#¤%&/()=?ˋ",
        "QWERTYUIOPÅˆ",
        "ASDFGHJKLØÆ*",
        ">ZXCVBNM;:_"
    ),
    third: concat!(
        "  @£$€ {[]} ´",
        "  €        ˜",
        "            ",
        "       µ   "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static PORTUGUESE: Layout = Layout {
    id: "pt",
    name: "Portuguese",
    plain: concat!(
        "\\1234567890'«",
        "qwertyuiop+´",
        "asdfghjklçº˜",
        "<zxcvbnm,.-"
    ),
    shifted: concat!(
        "|!\"#$%&/()=?»",
        "QWERTYUIOP*ˋ",
        "ASDFGHJKLÇªˆ",
        ">ZXCVBNM;:_"
    ),
    third: concat!(
        "  @£§€ {[]}  ",
        "  €       ¨]",
        "            ",
        "           "
    ),
    ..Layout::EMPTY
};

pub static BRAZILIAN: Layout = Layout {
    id: "br",
    name: "Portuguese (Brazil)",
    plain: concat!(
        "'1234567890-=",
        "qwertyuiop´[",
        "asdfghjklç˜]",
        "\\zxcvbnm,.;",
        "/"
    ),
    shifted: concat!(
        "\"!@#$%¨&*()_+",
        "QWERTYUIOPˋ{",
        "ASDFGHJKLÇˆ}",
        "|ZXCVBNM<>:",
        "?"
    ),
    third: concat!(
        " ¹²³£¢¬     §",
        "/?°        ª",
        "           º",
        "           ",
        "°"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static SPANISH: Layout = Layout {
    id: "es",
    name: "Spanish",
    plain: concat!(
        "º1234567890'¡",
        "qwertyuiopˋ+",
        "asdfghjklñ´ç",
        "<zxcvbnm,.-"
    ),
    shifted: concat!(
        "ª!\"·$%&/()=?¿",
        "QWERTYUIOPˆ*",
        "ASDFGHJKLÑ¨Ç",
        ">ZXCVBNM;:_"
    ),
    third: concat!(
        "\\|@#˜€¬      ",
        "  €       []",
        "          {}",
        "           "
    ),
    ..Layout::EMPTY
};

pub static LATIN_AMERICAN: Layout = Layout {
    id: "latin-america",
    name: "Spanish (Latin America)",
    plain: concat!(
        "|1234567890'¿",
        "qwertyuiop´+",
        "asdfghjklñ{}",
        "<zxcvbnm,.-"
    ),
    shifted: concat!(
        "°!\"#$%&/()=?¡",
        "QWERTYUIOP¨*",
        "ASDFGHJKLÑ[]",
        ">ZXCVBNM;:_"
    ),
    third: concat!(
        "¬          \\ ",
        "@          ~",
        "          ˆˋ",
        "           "
    ),
    ..Layout::EMPTY
};

pub static SWEDISH: Layout = Layout {
    id: "se",
    name: "Swedish and Finnish",
    plain: concat!(
        "§1234567890+´",
        "qwertyuiopå¨",
        "asdfghjklöä'",
        "<zxcvbnm,.-"
    ),
    shifted: concat!(
        "½!\"#¤%&/()=?ˋ",
        "QWERTYUIOPÅˆ",
        "ASDFGHJKLÖÄ*",
        ">ZXCVBNM;:_"
    ),
    third: concat!(
        "  @£$€ {[]}\\ ",
        "  €        ˜",
        "            ",
        "|      µ   "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static BELGIAN: Layout = Layout {
    id: "be",
    name: "Belgian",
    plain: concat!(
        "²&é\"'(§è!çà)-",
        "azertyuiopˆ$",
        "qsdfghjklmùµ",
        "<wxcvbn,;:="
    ),
    shifted: concat!(
        "³1234567890°_",
        "AZERTYUIOP¨*",
        "QSDFGHJKLM%£",
        ">WXCVBN?./+"
    ),
    third: concat!(
        " |@#{[^  {}  ",
        "  €       []",
        "          ´ˋ",
        "\\         ˜"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static CANADIAN_FRENCH: Layout = Layout {
    id: "ca",
    name: "French (Canada)",
    plain: concat!(
        "#1234567890-=",
        "qwertyuiopˆ¸",
        "asdfghjkl;ˋ<",
        "«zxcvbnm,.é"
    ),
    shifted: concat!(
        "|!\"/$%?&*()_+",
        "QWERTYUIOPˆ¨",
        "ASDFGHJKL:ˋ>",
        "»ZXCVBNM'.É"
    ),
    third: concat!(
        "\\±@£¢¤¬¦²³¼½¾",
        "        §¶[]",
        "         ~{}",
        "°      µ¯ ´"
    ),
    ..Layout::EMPTY
};

pub static ICELANDIC: Layout = Layout {
    id: "is",
    name: "Icelandic",
    plain: concat!(
        "˚1234567890ö-",
        "qwertyuiopð'",
        "asdfghjklæ´+",
        "<zxcvbnm,.þ"
    ),
    shifted: concat!(
        "¨!\"#$%&/()=Ö_",
        "QWERTYUIOPÐ?",
        "ASDFGHJKLÆ'*",
        ">ZXCVBNM;:Þ"
    ),
    third: concat!(
        "°    € {[]}\\ ",
        "@ €        ~",
        "          ˆˋ",
        "|      µ   "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

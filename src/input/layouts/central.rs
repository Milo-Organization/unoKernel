//! Layouts with Latin letters for central and eastern Europe, and for Turkey.

use super::Layout;

pub static CROATIAN: Layout = Layout {
    id: "hr",
    name: "Croatian, Slovenian and Bosnian",
    plain: concat!(
        "¸1234567890'+",
        "qwertzuiopšđ",
        "asdfghjklčćž",
        "<yxcvbnm,.-"
    ),
    shifted: concat!(
        "¨!\"#$%&/()=?*",
        "QWERTZUIOPŠĐ",
        "ASDFGHJKLČĆŽ",
        ">YXCVBNM;:_"
    ),
    third: concat!(
        " ~ˇˆ˘˚˛`˙´˝¨¸",
        "\\|€       ÷×",
        "   []  łŁ ß¤",
        "    @{}§<> "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static CZECH: Layout = Layout {
    id: "cz",
    name: "Czech",
    plain: concat!(
        ";+ěščřžýáíé=´",
        "qwertzuiopú)",
        "asdfghjklů§¨",
        "\\yxcvbnm,.-"
    ),
    shifted: concat!(
        "˚1234567890%ˇ",
        "QWERTZUIOP/(",
        "ASDFGHJKL\"!'",
        "|YXCVBNM?:_"
    ),
    third: concat!(
        " ~ˇˆ˘˚˛ˋ˙´˝¨¸",
        "\\|€       ÷×",
        " đĐ[]  łŁ$ß¤",
        "  #&@{} <>*"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static ESTONIAN: Layout = Layout {
    id: "ee",
    name: "Estonian",
    plain: concat!(
        "ˇ1234567890+´",
        "qwertyuiopüõ",
        "asdfghjklöä'",
        "<zxcvbnm,.-"
    ),
    shifted: concat!(
        "˜!\"#¤%&/()=?ˋ",
        "QWERTYUIOPÜÕ",
        "ASDFGHJKLÖÄ*",
        ">ZXCVBNM;:_"
    ),
    third: concat!(
        "  @£$€ {[]}\\ ",
        "  €        §",
        " š        ˆ½",
        "|ž         "
    ),
    fourth: concat!(
        "             ",
        "            ",
        "          ^ ",
        "           "
    ),
    has_comma: true,
};

pub static HUNGARIAN: Layout = Layout {
    id: "hu",
    name: "Hungarian",
    plain: concat!(
        "0123456789öüó",
        "qwertzuiopőú",
        "asdfghjkléáű",
        "íyxcvbnm,.-"
    ),
    shifted: concat!(
        "§'\"+!%/=()ÖÜÓ",
        "QWERTZUIOPŐÚ",
        "ASDFGHJKLÉÁŰ",
        "ÍYXCVBNM?:_"
    ),
    third: concat!(
        " ~ˇˆ˘˚˛`˙´˝¨¸",
        "\\|Ä   €Í  ÷×",
        "äđĐ[] íłŁ$ß¤",
        "<>#&@{}<;>*"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static LATVIAN: Layout = Layout {
    id: "lv",
    name: "Latvian",
    plain: concat!(
        "`1234567890-=",
        "qwertyuiop[]",
        "asdfghjkl;'˚",
        "\\zxcvbnm,./"
    ),
    shifted: concat!(
        "˜!@#$%^&*()_+",
        "QWERTYUIOP{}",
        "ASDFGHJKL:\"|",
        "|ZXCVBNM<>?"
    ),
    third: concat!(
        "  «»€ ’    – ",
        "  ēŗ  ūīõ   ",
        "āš  ģ  ķļ ´ ",
        " ž č  ņ    "
    ),
    fourth: concat!(
        "    §° ±×  — ",
        "            ",
        "          ¨ ",
        "           "
    ),
    ..Layout::EMPTY
};

pub static LITHUANIAN: Layout = Layout {
    id: "lt",
    name: "Lithuanian",
    plain: concat!(
        "`ąčęėįšųū90-ž",
        "qwertyuiop[]",
        "asdfghjkl;'\\",
        "\\zxcvbnm,./"
    ),
    shifted: concat!(
        "~ĄČĘĖĮŠŲŪ()_Ž",
        "QWERTYUIOP{}",
        "ASDFGHJKL:\"|",
        "|ZXCVBNM<>?"
    ),
    third: concat!(
        " 1234567890 =",
        "  €         ",
        "            ",
        "           "
    ),
    fourth: concat!(
        " !@#$%^&*   +",
        "            ",
        "            ",
        "           "
    ),
    has_comma: true,
};

pub static POLISH: Layout = Layout {
    id: "pl",
    name: "Polish",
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
    third: concat!(
        "             ",
        "  ę   € ó   ",
        "ąś      ł   ",
        " żźć  ń    "
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static ROMANIAN: Layout = Layout {
    id: "ro",
    name: "Romanian",
    plain: concat!(
        "„1234567890-=",
        "qwertyuiopăî",
        "asdfghjklșțâ",
        "\\zxcvbnm,./"
    ),
    shifted: concat!(
        "”!@#$%^&*()_+",
        "QWERTYUIOPĂÎ",
        "ASDFGHJKLȘȚÂ",
        "|ZXCVBNM;:?"
    ),
    third: concat!(
        "`˜ˇˆ˘˚˛ˋ˙´˝¨¸",
        "  €      §[]",
        " ßđ     ł;'\\",
        "   ©    <> "
    ),
    fourth: concat!(
        "~          –±",
        "          {}",
        "         :\"|",
        "        «» "
    ),
    has_comma: true,
};

pub static ROMANIAN_PROGRAMMERS: Layout = Layout {
    id: "ro-programmers",
    name: "Romanian (for programmers)",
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
    third: concat!(
        " ˜ˇˆ˘˚˛ˋ˙´˝¨¸",
        "âß€ ț  î §„”",
        "ășđ     ł   ",
        "   ©    «» "
    ),
    fourth: concat!(
        "           –±",
        "            ",
        "            ",
        "           "
    ),
    ..Layout::EMPTY
};

pub static SLOVAK: Layout = Layout {
    id: "sk",
    name: "Slovak",
    plain: concat!(
        ";+ľščťžýáíé=´",
        "qwertzuiopúä",
        "asdfghjklô§ň",
        "&yxcvbnm,.-"
    ),
    shifted: concat!(
        "˚1234567890%ˇ",
        "QWERTZUIOP/(",
        "ASDFGHJKL\"!)",
        "*YXCVBNM?:_"
    ),
    third: concat!(
        " ~ˇˆ˘˚˛`˙´˝¨¸",
        "\\|€      '÷×",
        " đĐ[]  łŁ$ß¤",
        "<>#&@{} <>*"
    ),
    has_comma: true,
    ..Layout::EMPTY
};

pub static TURKISH: Layout = Layout {
    id: "tr",
    name: "Turkish",
    plain: concat!(
        "\"1234567890*-",
        "qwertyuıopğü",
        "asdfghjklşi,",
        "<zxcvbnmöç."
    ),
    shifted: concat!(
        "é!'ˆ+%&/()=?_",
        "QWERTYUIOPĞÜ",
        "ASDFGHJKLŞİ;",
        ">ZXCVBNMÖÇ:"
    ),
    third: concat!(
        "<>£#$½ {[]}\\|",
        "@ € ₺  i  ¨˜",
        "æß       ´ ˋ",
        "|          "
    ),
    fourth: concat!(
        "             ",
        "       İ    ",
        "            ",
        "           "
    ),
    has_comma: true,
};

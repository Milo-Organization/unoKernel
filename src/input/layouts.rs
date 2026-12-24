//! What is printed on the keys, for different countries. Someone chooses one of
//! these, because keyboards do not tell. That is kept in a file on the unoKernel
//! partition.

use crate::abi::Error;
use crate::unofs::{self, Path};

const FILE: &str = "/keyboard.txt";

/// What the keys type. Each text has the keys row by row, as `place_of` counts
/// them, and a space for a key that does nothing.
pub struct Layout {
    /// What the file has. This must not change any more.
    id: &'static str,
    pub name: &'static str,
    plain: &'static str,
    shifted: &'static str,
    /// With the right Alt key. If there is nothing, that is just another Alt.
    third: &'static str,
    /// The number pad has a comma and not a dot.
    has_comma: bool,
}

/// Accents that wait for a letter: what the tables above call them, what they
/// are on their own, and pairs of letters without and with them. The last two are
/// quotation marks that work like this as well.
const ACCENTS: [(char, char, &str); 7] = [
    ('ˋ', '`', "aàeèiìoòuùAÀEÈIÌOÒUÙ"),
    ('´', '´', "aáeéiíoóuúyýAÁEÉIÍOÓUÚYÝ"),
    ('ˆ', '^', "aâeêiîoôuûAÂEÊIÎOÔUÛ"),
    ('˜', '~', "aãnñoõAÃNÑOÕ"),
    ('¨', '¨', "aäeëiïoöuüyÿAÄEËIÏOÖUÜ"),
    ('ʼ', '\'', "aáeéiíoóuúyýcçAÁEÉIÍOÓUÚYÝCÇ"),
    ('ˮ', '"', "aäeëiïoöuüyÿAÄEËIÏOÖUÜ"),
];

/// The first one counts if nobody has chosen.
pub const ALL: [Layout; 15] = [
    Layout {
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
        third: "",
        has_comma: false,
    },
    Layout {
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
        has_comma: false,
    },
    Layout {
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
        has_comma: false,
    },
    Layout {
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
        third: "",
        has_comma: false,
    },
    Layout {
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
    },
    Layout {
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
        has_comma: false,
    },
    Layout {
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
    },
    Layout {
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
        has_comma: false,
    },
    Layout {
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
        has_comma: false,
    },
    Layout {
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
    },
    Layout {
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
        has_comma: false,
    },
    Layout {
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
    },
    Layout {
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
        has_comma: false,
    },
    Layout {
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
        has_comma: false,
    },
    Layout {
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
    },
];

/// Where the character for a code is in the texts.
fn place_of(code: u8) -> Option<usize> {
    let place = match code {
        0x29 => 0,
        0x02..=0x0D => code - 0x02 + 1,
        0x10..=0x1B => code - 0x10 + 13,
        0x1E..=0x28 => code - 0x1E + 25,
        // To the left of Enter, or above it.
        0x2B => 36,
        // To the right of the left Shift key, which not all keyboards have.
        0x56 => 37,
        0x2C..=0x35 => code - 0x2C + 38,
        // To the left of the right Shift key, only in Brazil.
        0x73 => 48,
        _ => return None,
    };
    Some(place.into())
}

impl Layout {
    pub fn has_third(&self) -> bool {
        !self.third.is_empty()
    }

    /// What a key types, for those that are not the same everywhere. Accents that
    /// wait for a letter are in here as the tables have them.
    pub fn character(&self, code: u8, shift: bool, caps: bool, third: bool) -> Option<char> {
        match code {
            0x53 => return Some(if self.has_comma { ',' } else { '.' }),
            0x7E => return Some('.'),
            _ => {}
        }
        let place = place_of(code)?;
        let get = |text: &str| text.chars().nth(place).filter(|&found| found != ' ');
        if third {
            let character = get(self.third)?;
            return Some(if shift != caps {
                capital(character).unwrap_or(character)
            } else {
                character
            });
        }
        let (plain, shifted) = (get(self.plain), get(self.shifted));
        // Caps Lock is only for letters.
        let large = plain.and_then(capital);
        match (shift, caps) {
            (false, true) if large.is_some() => large,
            // Some keys have another letter with Shift, and not the capital one.
            (true, true) if large.is_some() && large == shifted => plain,
            (true, _) => shifted,
            (false, _) => plain,
        }
    }
}

/// The capital letter for a small one.
fn capital(character: char) -> Option<char> {
    let mut capital = character.to_uppercase();
    let first = capital.next().filter(|&first| first != character);
    // In all of these languages, two of them are not what the key means. The sign
    // for a millionth is no letter either.
    first.filter(|_| capital.next().is_none() && character != 'µ')
}

/// What an accent is on its own, if this waits for a letter.
pub fn accent(character: char) -> Option<char> {
    let accent = ACCENTS.iter().find(|(waiting, ..)| *waiting == character);
    accent.map(|&(_, alone, _)| alone)
}

/// Puts an accent on a letter, if they go together.
pub fn combine(waiting: char, letter: char) -> Option<char> {
    let (_, alone, pairs) = ACCENTS.iter().find(|(accent, ..)| *accent == waiting)?;
    if letter == ' ' {
        return Some(*alone);
    }
    let mut pairs = pairs.chars();
    while let (Some(without), Some(with)) = (pairs.next(), pairs.next()) {
        if without == letter {
            return Some(with);
        }
    }
    None
}

/// Reads which one is chosen. Needs unoFS.
pub fn load() -> usize {
    let mut buffer = [0; 32];
    let count = Path::TOP
        .join(FILE)
        .and_then(|path| unofs::read(&path, 0, &mut buffer))
        .unwrap_or(0);
    find(&buffer[..count])
}

/// Someone can change the file, so what makes no sense counts as the first one.
fn find(data: &[u8]) -> usize {
    let id = str::from_utf8(data).unwrap_or("").trim();
    ALL.iter().position(|layout| layout.id == id).unwrap_or(0)
}

pub fn save(layout: &Layout) -> Result<(), Error> {
    let path = Path::TOP.join(FILE)?;
    let data = layout.id.as_bytes();
    unofs::replace(&path, data.len() as u64, &mut unofs::from_slice(data))
}

pub fn self_test() {
    for (place, layout) in ALL.iter().enumerate() {
        let id = layout.id;
        assert_eq!(find(id.as_bytes()), place);
        let keys = layout.plain.chars().count();
        assert!(matches!(keys, 48 | 49), "{id}");
        assert_eq!(layout.shifted.chars().count(), keys, "{id}");
        assert!(!layout.has_third() || layout.third.chars().count() == keys);
        // Nobody can work without these.
        let texts = [layout.plain, layout.shifted, layout.third];
        let types = |wanted| {
            texts.iter().any(|text| text.contains(wanted))
                || ACCENTS.iter().any(|&(waiting, alone, _)| {
                    alone == wanted && texts.iter().any(|text| text.contains(waiting))
                })
        };
        for wanted in '!'..='~' {
            // The real keyboards do not have these either.
            let is_missing = matches!(
                (id, wanted),
                ("it", '`' | '~' | '{' | '}') | ("pt" | "br", '€')
            );
            assert!(types(wanted) || is_missing, "{id} has no {wanted}");
        }
    }
    assert_eq!(find(b"mars"), 0);
    assert_eq!(find(b"de\r\n"), 6);
    assert_eq!(combine('´', 'e'), Some('é'));
    assert_eq!(combine('ˮ', ' '), Some('"'));
    assert_eq!(combine('ˆ', 'x'), None);
}

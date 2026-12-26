//! What is printed on the keys, for different countries. Someone chooses one or two
//! of these, because keyboards do not tell. That is kept in a file on the unoKernel
//! partition.

mod central;
mod cyrillic;
mod others;
mod test;
mod western;

pub use test::self_test;

use crate::abi::Error;
use crate::storage::unofs::{self, Path};

const FILE: &str = "/keyboard.txt";

/// What the keys type. Each text has the keys row by row, as `place_of` counts
/// them, and a space for a key that does nothing.
pub struct Layout {
    /// What the file has. This must not change any more.
    pub id: &'static str,
    pub name: &'static str,
    plain: &'static str,
    shifted: &'static str,
    /// With the right Alt key. If there is nothing, that is just another Alt.
    third: &'static str,
    /// With Shift as well, where that is not the capital letter.
    fourth: &'static str,
    /// The number pad has a comma and not a dot.
    has_comma: bool,
}

/// The first one counts if nobody has chosen. The others are in the order of their
/// names.
pub static ALL: [&Layout; 44] = [
    &western::US,
    &others::ARABIC,
    &others::ARMENIAN,
    &cyrillic::BELARUSIAN,
    &western::BELGIAN,
    &cyrillic::BULGARIAN,
    &cyrillic::BULGARIAN_PHONETIC,
    &central::CROATIAN,
    &central::CZECH,
    &western::DANISH,
    &western::DVORAK,
    &western::UK,
    &western::US_INTERNATIONAL,
    &central::ESTONIAN,
    &western::FRENCH,
    &western::CANADIAN_FRENCH,
    &others::GEORGIAN,
    &western::GERMAN,
    &western::SWISS_GERMAN,
    &others::GREEK,
    &others::HEBREW,
    &central::HUNGARIAN,
    &western::ICELANDIC,
    &western::ITALIAN,
    &cyrillic::KAZAKH,
    &central::LATVIAN,
    &central::LITHUANIAN,
    &cyrillic::MACEDONIAN,
    &western::NORWEGIAN,
    &others::PERSIAN,
    &central::POLISH,
    &western::PORTUGUESE,
    &western::BRAZILIAN,
    &central::ROMANIAN,
    &central::ROMANIAN_PROGRAMMERS,
    &cyrillic::RUSSIAN,
    &cyrillic::SERBIAN,
    &central::SLOVAK,
    &western::SPANISH,
    &western::LATIN_AMERICAN,
    &western::SWEDISH,
    &others::THAI,
    &central::TURKISH,
    &cyrillic::UKRAINIAN,
];

/// The layouts that someone switches between with Windows and Space, as places in
/// `ALL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub first: usize,
    pub second: Option<usize>,
}

impl Choice {
    pub const DEFAULT: Self = Self {
        first: 0,
        second: None,
    };

    /// All that take part. If none of the chosen ones has Latin letters, the first
    /// layout of all is there too, because commands and many passwords need them.
    fn all(self) -> impl Iterator<Item = usize> + Clone {
        let second = self.second.filter(|&second| second != self.first);
        let has_latin = |place: usize| ALL[place].has_latin();
        let is_enough = has_latin(self.first) || second.is_some_and(has_latin);
        let extra = (!is_enough).then_some(0);
        [Some(self.first), second, extra].into_iter().flatten()
    }

    /// The one that comes after another one, or the same if it is the only one.
    pub fn after(self, place: usize) -> usize {
        let mut rest = self.all().skip_while(|&other| other != place);
        rest.nth(1).unwrap_or(self.first)
    }

    /// The first one with Latin letters.
    pub fn latin(self) -> usize {
        self.all()
            .find(|&place| ALL[place].has_latin())
            .unwrap_or(0)
    }

    pub fn is_several(self) -> bool {
        self.all().count() > 1
    }

    pub fn has(self, place: usize) -> bool {
        self.all().any(|other| other == place)
    }
}

/// Accents that wait for a letter: what the tables call them, what they are on their
/// own, and pairs of small letters without and with them. Two of them are quotation
/// marks that work like this as well.
const ACCENTS: [(char, char, &str); 16] = [
    ('ˋ', '`', "aàeèiìoòuù"),
    ('´', '´', "aácćeéiílĺnńoórŕsśuúyýzź"),
    ('ˆ', '^', "aâeêgĝiîoôuû"),
    ('˜', '~', "aãnñoõ"),
    ('¨', '¨', "aäeëiïoöuüyÿιϊυϋ"),
    ('ʼ', '\'', "aáeéiíoóuúyýcçгѓкќ"),
    ('ˮ', '"', "aäeëiïoöuüyÿ"),
    ('ˇ', 'ˇ', "cčdďeělľnňrřsštťzž"),
    ('˘', '˘', "aăgğ"),
    ('˚', '°', "aåuů"),
    ('˛', '˛', "aąeęiįuų"),
    ('˙', '˙', "eėgġzż"),
    ('˝', '˝', "oőuű"),
    ('¸', '¸', "cçgģkķlļnņrŗsştţ"),
    ('΄', '΄', "αάεέηήιίοόυύωώ"),
    ('΅', '΅', "ιΐυΰ"),
];

/// One key of an Arabic keyboard types two letters. In the tables, it has the
/// character that stands for both.
const PAIRS: [(char, char, char); 4] = [
    ('\u{FEFB}', '\u{644}', '\u{627}'),
    ('\u{FEF7}', '\u{644}', '\u{623}'),
    ('\u{FEF9}', '\u{644}', '\u{625}'),
    ('\u{FEF5}', '\u{644}', '\u{622}'),
];

/// Keeps two letters next to each other from joining. Persian needs that all the
/// time.
const NOT_JOINED: char = '\u{200C}';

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
    const EMPTY: Self = Self {
        id: "",
        name: "",
        plain: "",
        shifted: "",
        third: "",
        fourth: "",
        has_comma: false,
    };

    pub fn has_third(&self) -> bool {
        !self.third.is_empty()
    }

    /// Without these, nobody can type commands or use shortcuts.
    pub fn has_latin(&self) -> bool {
        self.plain.contains('a')
    }

    /// What a key types, for those that are not the same everywhere. Accents that
    /// wait for a letter are in here as the tables have them.
    pub fn character(&self, code: u8, shift: bool, caps: bool, third: bool) -> Option<char> {
        match code {
            0x39 if shift && core::ptr::eq(self, &others::PERSIAN) => return Some(NOT_JOINED),
            0x39 => return Some(' '),
            0x53 => return Some(if self.has_comma { ',' } else { '.' }),
            0x7E => return Some('.'),
            _ => {}
        }
        let place = place_of(code)?;
        let get = |text: &str| text.chars().nth(place).filter(|&found| found != ' ');
        if third {
            if let Some(fourth) = get(self.fourth).filter(|_| shift) {
                return Some(fourth);
            }
            let character = get(self.third)?;
            return Some(if shift != caps {
                capital(character).unwrap_or(character)
            } else {
                character
            });
        }
        let (plain, shifted) = (get(self.plain), get(self.shifted));
        // Caps Lock is only for letters. In Turkish, the capital i keeps its dot.
        let large = match (plain, shifted) {
            (Some('i'), Some('İ')) => shifted,
            _ => plain.and_then(capital),
        };
        match (shift, caps) {
            (false, true) if large.is_some() => large,
            // Some keys have another letter with Shift, and not the capital one.
            (true, true) if large.is_some() && large == shifted => plain,
            // Letters without capital ones are the same with Shift, if there is
            // nothing else on the key.
            (true, _) if !self.has_latin() => shifted.or(plain),
            (true, _) => shifted,
            (false, _) => plain,
        }
    }
}

/// The capital letter for a small one.
fn capital(character: char) -> Option<char> {
    // Georgian has them only for whole words in headings, so no key types them.
    if matches!(character, 'µ' | '\u{10D0}'..='\u{10FF}') {
        return None;
    }
    let mut capital = character.to_uppercase();
    let first = capital.next().filter(|&first| first != character);
    // In all of these languages, two of them are not what the key means.
    first.filter(|_| capital.next().is_none())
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
        if capital(without) == Some(letter) {
            return capital(with);
        }
    }
    None
}

/// The two letters of a key that types both at once.
pub fn split(character: char) -> Option<(char, char)> {
    let pair = PAIRS.iter().find(|(both, ..)| *both == character);
    pair.map(|&(_, first, second)| (first, second))
}

/// Reads which ones are chosen. Needs unoFS.
pub fn load() -> Choice {
    let mut buffer = [0; 64];
    let count = Path::TOP
        .join(FILE)
        .and_then(|path| unofs::read(&path, 0, &mut buffer))
        .unwrap_or(0);
    find(&buffer[..count])
}

/// The file has a line for each. Someone can change it, so what makes no sense does
/// not count.
fn find(data: &[u8]) -> Choice {
    let mut lines = str::from_utf8(data).unwrap_or("").lines().map(str::trim);
    let mut next = || {
        let id = lines.next()?;
        ALL.iter().position(|layout| layout.id == id)
    };
    Choice {
        first: next().unwrap_or(0),
        second: next(),
    }
}

pub fn save(choice: Choice) -> Result<(), Error> {
    let path = Path::TOP.join(FILE)?;
    let mut data = [0; 64];
    let mut length = 0;
    let second = choice.second.map_or("", |second| ALL[second].id);
    for part in [ALL[choice.first].id, "\n", second] {
        data[length..length + part.len()].copy_from_slice(part.as_bytes());
        length += part.len();
    }
    let data = &data[..length];
    unofs::replace(&path, data.len() as u64, &mut unofs::from_slice(data))
}

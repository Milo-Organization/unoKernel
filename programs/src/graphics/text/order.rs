//! Text that goes from right to left, as in Hebrew and Arabic, and how the letters of
//! Arabic join. This follows the Unicode rules for text with both directions, without
//! the invisible characters that change it by hand.

/// Longer lines stay in the order that they are stored in.
pub(super) const MOST: usize = 1000;

/// How a letter looks alone, at the end of a word, at its start and in the middle. Some
/// never join the one after them, and so have no last two.
#[rustfmt::skip]
static FORMS: [[u16; 5]; 76] = [
    [0x0621, 0xFE80, 0, 0, 0],
    [0x0622, 0xFE81, 0xFE82, 0, 0],
    [0x0623, 0xFE83, 0xFE84, 0, 0],
    [0x0624, 0xFE85, 0xFE86, 0, 0],
    [0x0625, 0xFE87, 0xFE88, 0, 0],
    [0x0626, 0xFE89, 0xFE8A, 0xFE8B, 0xFE8C],
    [0x0627, 0xFE8D, 0xFE8E, 0, 0],
    [0x0628, 0xFE8F, 0xFE90, 0xFE91, 0xFE92],
    [0x0629, 0xFE93, 0xFE94, 0, 0],
    [0x062A, 0xFE95, 0xFE96, 0xFE97, 0xFE98],
    [0x062B, 0xFE99, 0xFE9A, 0xFE9B, 0xFE9C],
    [0x062C, 0xFE9D, 0xFE9E, 0xFE9F, 0xFEA0],
    [0x062D, 0xFEA1, 0xFEA2, 0xFEA3, 0xFEA4],
    [0x062E, 0xFEA5, 0xFEA6, 0xFEA7, 0xFEA8],
    [0x062F, 0xFEA9, 0xFEAA, 0, 0],
    [0x0630, 0xFEAB, 0xFEAC, 0, 0],
    [0x0631, 0xFEAD, 0xFEAE, 0, 0],
    [0x0632, 0xFEAF, 0xFEB0, 0, 0],
    [0x0633, 0xFEB1, 0xFEB2, 0xFEB3, 0xFEB4],
    [0x0634, 0xFEB5, 0xFEB6, 0xFEB7, 0xFEB8],
    [0x0635, 0xFEB9, 0xFEBA, 0xFEBB, 0xFEBC],
    [0x0636, 0xFEBD, 0xFEBE, 0xFEBF, 0xFEC0],
    [0x0637, 0xFEC1, 0xFEC2, 0xFEC3, 0xFEC4],
    [0x0638, 0xFEC5, 0xFEC6, 0xFEC7, 0xFEC8],
    [0x0639, 0xFEC9, 0xFECA, 0xFECB, 0xFECC],
    [0x063A, 0xFECD, 0xFECE, 0xFECF, 0xFED0],
    [0x0641, 0xFED1, 0xFED2, 0xFED3, 0xFED4],
    [0x0642, 0xFED5, 0xFED6, 0xFED7, 0xFED8],
    [0x0643, 0xFED9, 0xFEDA, 0xFEDB, 0xFEDC],
    [0x0644, 0xFEDD, 0xFEDE, 0xFEDF, 0xFEE0],
    [0x0645, 0xFEE1, 0xFEE2, 0xFEE3, 0xFEE4],
    [0x0646, 0xFEE5, 0xFEE6, 0xFEE7, 0xFEE8],
    [0x0647, 0xFEE9, 0xFEEA, 0xFEEB, 0xFEEC],
    [0x0648, 0xFEED, 0xFEEE, 0, 0],
    [0x0649, 0xFEEF, 0xFEF0, 0xFBE8, 0xFBE9],
    [0x064A, 0xFEF1, 0xFEF2, 0xFEF3, 0xFEF4],
    [0x0671, 0xFB50, 0xFB51, 0, 0],
    [0x0677, 0xFBDD, 0, 0, 0],
    [0x0679, 0xFB66, 0xFB67, 0xFB68, 0xFB69],
    [0x067A, 0xFB5E, 0xFB5F, 0xFB60, 0xFB61],
    [0x067B, 0xFB52, 0xFB53, 0xFB54, 0xFB55],
    [0x067E, 0xFB56, 0xFB57, 0xFB58, 0xFB59],
    [0x067F, 0xFB62, 0xFB63, 0xFB64, 0xFB65],
    [0x0680, 0xFB5A, 0xFB5B, 0xFB5C, 0xFB5D],
    [0x0683, 0xFB76, 0xFB77, 0xFB78, 0xFB79],
    [0x0684, 0xFB72, 0xFB73, 0xFB74, 0xFB75],
    [0x0686, 0xFB7A, 0xFB7B, 0xFB7C, 0xFB7D],
    [0x0687, 0xFB7E, 0xFB7F, 0xFB80, 0xFB81],
    [0x0688, 0xFB88, 0xFB89, 0, 0],
    [0x068C, 0xFB84, 0xFB85, 0, 0],
    [0x068D, 0xFB82, 0xFB83, 0, 0],
    [0x068E, 0xFB86, 0xFB87, 0, 0],
    [0x0691, 0xFB8C, 0xFB8D, 0, 0],
    [0x0698, 0xFB8A, 0xFB8B, 0, 0],
    [0x06A4, 0xFB6A, 0xFB6B, 0xFB6C, 0xFB6D],
    [0x06A6, 0xFB6E, 0xFB6F, 0xFB70, 0xFB71],
    [0x06A9, 0xFB8E, 0xFB8F, 0xFB90, 0xFB91],
    [0x06AD, 0xFBD3, 0xFBD4, 0xFBD5, 0xFBD6],
    [0x06AF, 0xFB92, 0xFB93, 0xFB94, 0xFB95],
    [0x06B1, 0xFB9A, 0xFB9B, 0xFB9C, 0xFB9D],
    [0x06B3, 0xFB96, 0xFB97, 0xFB98, 0xFB99],
    [0x06BA, 0xFB9E, 0xFB9F, 0, 0],
    [0x06BB, 0xFBA0, 0xFBA1, 0xFBA2, 0xFBA3],
    [0x06BE, 0xFBAA, 0xFBAB, 0xFBAC, 0xFBAD],
    [0x06C0, 0xFBA4, 0xFBA5, 0, 0],
    [0x06C1, 0xFBA6, 0xFBA7, 0xFBA8, 0xFBA9],
    [0x06C5, 0xFBE0, 0xFBE1, 0, 0],
    [0x06C6, 0xFBD9, 0xFBDA, 0, 0],
    [0x06C7, 0xFBD7, 0xFBD8, 0, 0],
    [0x06C8, 0xFBDB, 0xFBDC, 0, 0],
    [0x06C9, 0xFBE2, 0xFBE3, 0, 0],
    [0x06CB, 0xFBDE, 0xFBDF, 0, 0],
    [0x06CC, 0xFBFC, 0xFBFD, 0xFBFE, 0xFBFF],
    [0x06D0, 0xFBE4, 0xFBE5, 0xFBE6, 0xFBE7],
    [0x06D2, 0xFBAE, 0xFBAF, 0, 0],
    [0x06D3, 0xFBB0, 0xFBB1, 0, 0],
];

const LAM: char = '\u{644}';
/// An alef after a lam melts into it. This is what comes out if nothing is before.
const WITH_LAM: [(char, u16); 4] = [
    ('\u{622}', 0xFEF5),
    ('\u{623}', 0xFEF7),
    ('\u{625}', 0xFEF9),
    ('\u{627}', 0xFEFB),
];
/// Takes the place of a character that is a part of another one now.
const NOTHING: char = '\u{200B}';

/// What a character does to the direction of a text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Left,
    Right,
    /// Like `Right`, but numbers after it are different.
    Arabic,
    Number,
    ArabicNumber,
    /// Plus and minus.
    Sign,
    /// What belongs to a number, such as a currency.
    Unit,
    /// Between the digits of a number.
    Separator,
    /// Goes on top of the character before.
    Mark,
    Space,
    Other,
}

fn kind_of(c: char) -> Kind {
    match c {
        'A'..='Z' | 'a'..='z' => Kind::Left,
        '0'..='9' | '\u{6F0}'..='\u{6F9}' => Kind::Number,
        '+' | '-' => Kind::Sign,
        '#' | '$' | '%' | '°' | '±' | '\u{A2}'..='\u{A5}' | '\u{20A0}'..='\u{20CF}' | '\u{66A}' => {
            Kind::Unit
        }
        ',' | '.' | ':' | '/' | '\u{A0}' | '\u{60C}' => Kind::Separator,
        ' ' | '\t' | '\n' | '\u{2000}'..='\u{200A}' | '\u{3000}' => Kind::Space,
        '\u{660}'..='\u{669}' | '\u{66B}' | '\u{66C}' => Kind::ArabicNumber,
        _ if is_mark(c) => Kind::Mark,
        '\u{590}'..='\u{5FF}' | '\u{7C0}'..='\u{85F}' | '\u{FB1D}'..='\u{FB4F}' | '\u{200F}' => {
            Kind::Right
        }
        '\u{600}'..='\u{7BF}'
        | '\u{860}'..='\u{8FF}'
        | '\u{FB50}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFE}' => Kind::Arabic,
        '\u{200E}' => Kind::Left,
        '\u{2010}'..='\u{2070}' | '\u{2190}'..='\u{2BFF}' | '\u{3001}'..='\u{3004}' => Kind::Other,
        _ if c.is_alphanumeric() => Kind::Left,
        _ => Kind::Other,
    }
}

/// Is this a sign on top of or below another character?
pub fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}' | '\u{591}'..='\u{5BD}' | '\u{5BF}' | '\u{5C1}' | '\u{5C2}'
        | '\u{5C4}' | '\u{5C5}' | '\u{5C7}' | '\u{610}'..='\u{61A}' | '\u{64B}'..='\u{65F}'
        | '\u{670}' | '\u{6D6}'..='\u{6DC}' | '\u{6DF}'..='\u{6E4}' | '\u{6E7}' | '\u{6E8}'
        | '\u{6EA}'..='\u{6ED}' | '\u{E31}' | '\u{E34}'..='\u{E3A}' | '\u{E47}'..='\u{E4E}'
        | '\u{483}'..='\u{487}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}'
        | '\u{20D0}'..='\u{20FF}' | '\u{3099}' | '\u{309A}' | '\u{FE20}'..='\u{FE2F}'
        | '\u{FC5E}'..='\u{FC63}' | '\u{200C}' | '\u{200D}' | '\u{FB1E}'
        | '\u{FE00}'..='\u{FE0F}')
}

/// Does any of this go from right to left?
pub fn has_right_to_left(text: &str) -> bool {
    // In all of these characters, the first byte is one of these. Most texts have none.
    let mut bytes = text.bytes();
    bytes.any(|byte| matches!(byte, 0xD6..=0xDF | 0xE0 | 0xEF))
        && text
            .chars()
            .any(|c| matches!(kind_of(c), Kind::Right | Kind::Arabic))
}

/// The direction of the first letter, which is the one for all of a text that says
/// nothing else about it.
pub fn starts_right_to_left(text: impl IntoIterator<Item = char>) -> bool {
    let mut kinds = text.into_iter().map(kind_of);
    let first = kinds.find(|kind| matches!(kind, Kind::Left | Kind::Right | Kind::Arabic));
    first.is_some_and(|kind| kind != Kind::Left)
}

/// Finds the level of each character. Those with an odd one go from right to left. A
/// level above another one is a piece inside of a piece that goes the other way.
pub fn levels(text: &[char], is_right_to_left: bool, levels: &mut [u8]) {
    let base = u8::from(is_right_to_left);
    let own = if is_right_to_left {
        Kind::Right
    } else {
        Kind::Left
    };
    for (level, &character) in levels.iter_mut().zip(text) {
        set(level, kind_of(character));
    }
    let count = levels.len().min(text.len());
    let levels = &mut levels[..count];
    let (mut before, mut strong) = (own, own);
    for level in levels.iter_mut() {
        let kind = match known(level) {
            Kind::Mark => before,
            Kind::Number if strong == Kind::Arabic => Kind::ArabicNumber,
            kind => kind,
        };
        if matches!(kind, Kind::Left | Kind::Right | Kind::Arabic) {
            strong = kind;
        }
        before = kind;
        let kind = if kind == Kind::Arabic {
            Kind::Right
        } else {
            kind
        };
        set(level, kind);
    }
    // One sign between two numbers belongs to them.
    for at in 1..count.saturating_sub(1) {
        let (before, after) = (known(&levels[at - 1]), known(&levels[at + 1]));
        let is_part = match known(&levels[at]) {
            Kind::Sign => before == Kind::Number,
            Kind::Separator => matches!(before, Kind::Number | Kind::ArabicNumber),
            _ => false,
        };
        if is_part && before == after {
            set(&mut levels[at], before);
        }
    }
    let mut at = 0;
    while at < count {
        let kind = known(&levels[at]);
        let end = at
            + levels[at..]
                .iter()
                .take_while(|&level| known(level) == kind)
                .count();
        if kind == Kind::Unit {
            let has_number = at > 0 && known(&levels[at - 1]) == Kind::Number
                || end < count && known(&levels[end]) == Kind::Number;
            let kind = if has_number {
                Kind::Number
            } else {
                Kind::Other
            };
            levels[at..end]
                .iter_mut()
                .for_each(|level| set(level, kind));
        }
        at = end;
    }
    let mut strong = own;
    for level in levels.iter_mut() {
        match known(level) {
            kind @ (Kind::Left | Kind::Right) => strong = kind,
            Kind::Number if strong == Kind::Left => set(level, Kind::Left),
            _ => {}
        }
    }
    turn_brackets(text, levels, own);
    // What has no direction goes with what is around it, if both sides agree.
    let is_neutral = |level: &u8| {
        !matches!(
            known(level),
            Kind::Left | Kind::Right | Kind::Number | Kind::ArabicNumber
        )
    };
    let side = |level: Option<&u8>| match level.map(known) {
        None => own,
        Some(Kind::Left) => Kind::Left,
        Some(_) => Kind::Right,
    };
    let mut at = 0;
    while at < count {
        let end = at
            + levels[at..]
                .iter()
                .take_while(|&level| is_neutral(level))
                .count();
        if end > at {
            let before = side(at.checked_sub(1).map(|at| &levels[at]));
            let after = side(levels.get(end));
            let kind = if before == after { before } else { own };
            levels[at..end]
                .iter_mut()
                .for_each(|level| set(level, kind));
        }
        at = end.max(at + 1);
    }
    for level in levels.iter_mut() {
        *level = match known(level) {
            Kind::Left => base * 2,
            Kind::Right => 1,
            _ => 2,
        };
    }
    // Spaces at the end stay at the end.
    for (level, &character) in levels.iter_mut().zip(text).rev() {
        if kind_of(character) != Kind::Space {
            break;
        }
        *level = base;
    }
}

/// Both brackets of a pair go in the same direction as what is in them.
fn turn_brackets(text: &[char], levels: &mut [u8], own: Kind) {
    // Deeper ones than this are rare.
    let mut open = [('\0', 0); 16];
    let mut depth = 0;
    let way = |level: &u8| match known(level) {
        Kind::Left => Some(Kind::Left),
        Kind::Right | Kind::Number | Kind::ArabicNumber => Some(Kind::Right),
        _ => None,
    };
    for at in 0..levels.len() {
        match text[at] {
            '(' | '[' | '{' if depth < open.len() => {
                open[depth] = (mirrored(text[at]), at);
                depth += 1;
            }
            ')' | ']' | '}' => {
                let known = open[..depth].iter().rposition(|(end, _)| *end == text[at]);
                let Some(place) = known else {
                    continue;
                };
                depth = place;
                let start = open[place].1;
                let mut inside = levels[start + 1..at].iter().filter_map(way);
                let Some(first) = inside.next() else {
                    continue;
                };
                let kind = if first == own || inside.any(|kind| kind == own) {
                    own
                } else {
                    let before = levels[..start].iter().rev().find_map(way);
                    before.unwrap_or(own)
                };
                set(&mut levels[start], kind);
                set(&mut levels[at], kind);
            }
            _ => {}
        }
    }
}

/// While the levels get worked out, they hold kinds, as those go through many steps.
fn known(level: &u8) -> Kind {
    KINDS[usize::from(*level)]
}

fn set(level: &mut u8, kind: Kind) {
    *level = kind as u8;
}

/// All kinds, in their order.
const KINDS: [Kind; 11] = [
    Kind::Left,
    Kind::Right,
    Kind::Arabic,
    Kind::Number,
    Kind::ArabicNumber,
    Kind::Sign,
    Kind::Unit,
    Kind::Separator,
    Kind::Mark,
    Kind::Space,
    Kind::Other,
];

/// Puts pieces into the order in which they are seen, from their levels.
pub fn reorder<T>(pieces: &mut [T], level_of: impl Fn(&T) -> u8) {
    let highest = pieces.iter().map(&level_of).max().unwrap_or(0);
    for lowest in (1..=highest).rev() {
        for part in pieces.chunk_by_mut(|a, b| (level_of(a) >= lowest) == (level_of(b) >= lowest)) {
            if level_of(&part[0]) >= lowest {
                part.reverse();
            }
        }
    }
}

/// Brackets open to the other side in text that goes the other way.
fn mirrored(character: char) -> char {
    const PAIRS: [(char, char); 6] = [
        ('(', ')'),
        ('[', ']'),
        ('{', '}'),
        ('<', '>'),
        ('«', '»'),
        ('‹', '›'),
    ];
    let mut pairs = PAIRS.iter();
    let other = pairs.find_map(|&(a, b)| match character {
        _ if character == a => Some(b),
        _ if character == b => Some(a),
        _ => None,
    });
    other.unwrap_or(character)
}

fn forms(character: char) -> Option<&'static [u16; 5]> {
    let code = u16::try_from(u32::from(character)).ok()?;
    let place = FORMS.binary_search_by_key(&code, |forms| forms[0]).ok()?;
    Some(&FORMS[place])
}

/// Does it join the letter after it?
fn joins_next(character: char) -> bool {
    matches!(character, '\u{640}' | '\u{200D}') || forms(character).is_some_and(|f| f[3] != 0)
}

/// Does it join the letter before it?
fn joins_last(character: char) -> bool {
    matches!(character, '\u{640}' | '\u{200D}') || forms(character).is_some_and(|f| f[2] != 0)
}

fn is_skipped(character: char) -> bool {
    is_mark(character) && !matches!(character, '\u{200C}' | '\u{200D}')
}

/// Signs that go above one that doubles the letter, and both of them as one.
const DOUBLED: char = '\u{651}';
const WITH_DOUBLED: [(char, char); 6] = [
    ('\u{64C}', '\u{FC5E}'),
    ('\u{64D}', '\u{FC5F}'),
    ('\u{64E}', '\u{FC60}'),
    ('\u{64F}', '\u{FC61}'),
    ('\u{650}', '\u{FC62}'),
    ('\u{670}', '\u{FC63}'),
];

fn join_marks(text: &mut [char]) {
    for at in 1..text.len() {
        let mark = match (text[at - 1], text[at]) {
            (DOUBLED, mark) | (mark, DOUBLED) => mark,
            _ => continue,
        };
        if let Some((_, both)) = WITH_DOUBLED.iter().find(|(single, _)| *single == mark) {
            (text[at - 1], text[at]) = (*both, NOTHING);
        }
    }
}

/// Joins the letters of Arabic. There are as many characters as before.
fn join(text: &mut [char]) {
    join_marks(text);
    // Is the last letter one that joins this one?
    let mut is_joined = false;
    for at in 0..text.len() {
        let character = text[at];
        if is_skipped(character) {
            continue;
        }
        let was_joined = core::mem::replace(&mut is_joined, joins_next(character));
        let Some(&[_, alone, last, first, middle]) = forms(character) else {
            continue;
        };
        let next = (at + 1..text.len()).find(|&next| !is_skipped(text[next]));
        let with = next.and_then(|next| {
            let mut pairs = WITH_LAM.iter();
            let (_, form) = pairs.find(|(alef, _)| character == LAM && *alef == text[next])?;
            Some((next, *form))
        });
        let form = if let Some((next, form)) = with {
            text[next] = NOTHING;
            is_joined = false;
            form + u16::from(was_joined)
        } else {
            let has_next = first != 0 && next.is_some_and(|next| joins_last(text[next]));
            match (was_joined && last != 0, has_next) {
                (false, false) => alone,
                (true, false) => last,
                (false, true) => first,
                (true, true) => middle,
            }
        };
        text[at] = char::from_u32(form.into()).unwrap_or(character);
    }
}

/// One character of a line, in the order in which they are seen.
#[derive(Clone, Copy)]
pub(super) struct Piece {
    pub(super) character: char,
    /// Its place in the text, counted in characters.
    pub(super) place: u16,
    level: u8,
}

impl Piece {
    pub(super) fn is_right_to_left(self) -> bool {
        self.level % 2 == 1
    }

    fn is_turned_mark(self) -> bool {
        self.is_right_to_left() && is_mark(self.character)
    }
}

/// A line with joined letters.
pub(super) struct Line {
    pieces: [Piece; MOST],
    length: usize,
}

impl Line {
    /// Nothing for a line that is too long. If nobody knows the direction, the first
    /// letter decides.
    pub(super) fn new(text: &str, is_right_to_left: Option<bool>) -> Option<Self> {
        let mut characters = ['\0'; MOST];
        let mut length = 0;
        for character in text.chars() {
            *characters.get_mut(length)? = character;
            length += 1;
        }
        let characters = &mut characters[..length];
        let is_right_to_left =
            is_right_to_left.unwrap_or_else(|| starts_right_to_left(characters.iter().copied()));
        let mut own = [0; MOST];
        levels(characters, is_right_to_left, &mut own[..length]);
        join(characters);
        let nothing = Piece {
            character: '\0',
            place: 0,
            level: 0,
        };
        let mut line = Self {
            pieces: [nothing; MOST],
            length,
        };
        for (place, (&character, &level)) in characters.iter().zip(&own).enumerate() {
            line.pieces[place] = Piece {
                character: if level % 2 == 1 {
                    mirrored(character)
                } else {
                    character
                },
                place: place as u16,
                level,
            };
        }
        let pieces = &mut line.pieces[..length];
        reorder(pieces, |piece| piece.level);
        // A mark has to come after its letter to end up on top of it.
        let mut at = 0;
        while at < length {
            let marks = pieces[at..]
                .iter()
                .take_while(|piece| piece.is_turned_mark());
            let end = (at + marks.count()).min(length - 1);
            if end > at {
                pieces[at..=end].reverse();
            }
            at = end + 1;
        }
        Some(line)
    }

    pub(super) fn pieces(&self) -> &[Piece] {
        &self.pieces[..self.length]
    }
}

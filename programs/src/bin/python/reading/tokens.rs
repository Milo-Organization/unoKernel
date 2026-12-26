//! Splits source text into tokens. How far lines are moved in becomes tokens as well.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// Why some source text makes no sense, and in which line.
#[derive(Clone, Debug)]
pub struct Problem {
    pub message: String,
    pub line: u32,
    /// The text ends too early, so more lines could still make sense of it.
    pub is_unfinished: bool,
    /// It is only about how far lines are moved in.
    pub is_indentation: bool,
}

impl Problem {
    pub fn new(line: u32, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            line,
            is_unfinished: false,
            is_indentation: false,
        }
    }

    fn unfinished(line: u32, message: &str) -> Self {
        Self {
            is_unfinished: true,
            ..Self::new(line, message)
        }
    }

    fn indentation(line: u32, message: &str) -> Self {
        Self {
            is_indentation: true,
            ..Self::new(line, message)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Name(Rc<str>),
    Keyword(&'static str),
    /// Digits in base 2, 8, 10 or 16.
    Int(Rc<str>, u32),
    Float(f64),
    /// Something like `2j`, for complex numbers.
    Imaginary(f64),
    Text(Rc<str>),
    Bytes(Rc<[u8]>),
    /// What is between the quotes of an f-string, and whether `\` stands for itself.
    Joined(Rc<str>, bool),
    Sign(&'static str),
    Newline,
    Indent,
    Dedent,
    End,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Kind,
    pub line: u32,
    /// Where it is in the text, in bytes.
    pub start: usize,
    pub end: usize,
}

const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// Longer ones come first.
const SIGNS: [&str; 47] = [
    "**=", "//=", ">>=", "<<=", "...", "**", "//", ">>", "<<", "<=", ">=", "==", "!=", "->", "+=",
    "-=", "*=", "/=", "%=", "&=", "|=", "^=", "@=", ":=", "+", "-", "*", "/", "%", "@", "&", "|",
    "^", "~", "<", ">", "(", ")", "[", "]", "{", "}", ",", ":", ".", ";", "=",
];

struct Reader<'a> {
    text: &'a str,
    at: usize,
    line: u32,
    tokens: Vec<Token>,
    /// How far the open blocks are moved in.
    indents: Vec<usize>,
    /// Open brackets. Lines do not matter inside of them.
    brackets: Vec<(char, u32)>,
}

pub fn read(text: &str) -> Result<Vec<Token>, Problem> {
    let mut reader = Reader {
        text,
        at: 0,
        line: 1,
        tokens: Vec::new(),
        indents: vec![0],
        brackets: Vec::new(),
    };
    // Some editors put this mark in front.
    if text.starts_with('\u{FEFF}') {
        reader.at = 3;
    }
    reader.read_all()?;
    Ok(reader.tokens)
}

fn is_name_start(character: char) -> bool {
    character == '_' || character.is_alphabetic()
}

fn is_name_part(character: char) -> bool {
    character == '_' || character.is_alphanumeric()
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn next(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn add(&mut self, kind: Kind, start: usize) {
        self.tokens.push(Token {
            kind,
            line: self.line,
            start,
            end: self.at,
        });
    }

    fn read_all(&mut self) -> Result<(), Problem> {
        let mut is_new_line = true;
        loop {
            if is_new_line && self.brackets.is_empty() {
                if !self.read_indent()? {
                    // The line has nothing in it.
                    if self.next().is_none() {
                        break;
                    }
                    self.at += 1;
                    self.line += 1;
                    continue;
                }
                is_new_line = false;
            }
            let start = self.at;
            let Some(character) = self.next() else { break };
            match character {
                '\n' => {
                    if self.brackets.is_empty() {
                        self.at += 1;
                        self.add(Kind::Newline, start);
                        is_new_line = true;
                    } else {
                        self.at += 1;
                    }
                    self.line += 1;
                }
                ' ' | '\t' | '\r' | '\u{C}' => self.at += 1,
                '#' => self.skip_line(),
                '\\' => {
                    let rest = self.rest()[1..].trim_start_matches('\r');
                    if rest.is_empty() {
                        return Err(Problem::unfinished(self.line, "unexpected end of the file"));
                    }
                    if !rest.starts_with('\n') {
                        let message = "unexpected character after line continuation character";
                        return Err(Problem::new(self.line, message));
                    }
                    self.at = self.text.len() - rest.len() + 1;
                    self.line += 1;
                }
                '0'..='9' => self.read_number()?,
                '.' if self.rest()[1..].starts_with(|c: char| c.is_ascii_digit()) => {
                    self.read_number()?;
                }
                '"' | '\'' => self.read_text("")?,
                _ if is_name_start(character) => self.read_name()?,
                _ => self.read_sign(character)?,
            }
        }
        if let Some(&(bracket, line)) = self.brackets.last() {
            let message = alloc::format!("'{bracket}' was never closed");
            return Err(Problem::unfinished(line, &message));
        }
        if !is_new_line {
            self.add(Kind::Newline, self.at);
        }
        for _ in 1..self.indents.len() {
            self.add(Kind::Dedent, self.at);
        }
        self.add(Kind::End, self.at);
        Ok(())
    }

    fn skip_line(&mut self) {
        let length = self.rest().find('\n').unwrap_or(self.rest().len());
        self.at += length;
    }

    /// Reads the space at the start of a line. Returns whether there is more in it.
    fn read_indent(&mut self) -> Result<bool, Problem> {
        let mut width = 0;
        while let Some(character) = self.next() {
            match character {
                ' ' => width += 1,
                '\t' => width = (width / 8 + 1) * 8,
                '\u{C}' => width = 0,
                '\r' => {}
                _ => break,
            }
            self.at += 1;
        }
        if self.next() == Some('#') {
            self.skip_line();
        }
        if matches!(self.next(), None | Some('\n')) {
            return Ok(false);
        }
        let last = *self.indents.last().unwrap_or(&0);
        if width > last {
            self.indents.push(width);
            self.add(Kind::Indent, self.at);
        }
        while width < *self.indents.last().unwrap_or(&0) {
            self.indents.pop();
            self.add(Kind::Dedent, self.at);
        }
        if width != *self.indents.last().unwrap_or(&0) {
            let message = "unindent does not match any outer indentation level";
            return Err(Problem::indentation(self.line, message));
        }
        Ok(true)
    }

    fn read_name(&mut self) -> Result<(), Problem> {
        let start = self.at;
        let rest = self.rest();
        let length = rest.find(|c| !is_name_part(c)).unwrap_or(rest.len());
        let name = &rest[..length];
        let is_prefix = name.len() <= 2 && name.chars().all(|c| "rRbBfFuU".contains(c));
        if is_prefix && rest[length..].starts_with(['"', '\'']) {
            let prefix = name.to_ascii_lowercase();
            self.at += length;
            return self.read_text(&prefix);
        }
        let keyword = KEYWORDS.iter().find(|&&keyword| keyword == name);
        let kind = match keyword {
            Some(keyword) => Kind::Keyword(keyword),
            None => Kind::Name(name.into()),
        };
        self.at += length;
        self.add(kind, start);
        Ok(())
    }

    fn read_sign(&mut self, character: char) -> Result<(), Problem> {
        let start = self.at;
        let rest = self.rest();
        let Some(sign) = SIGNS.iter().find(|sign| rest.starts_with(**sign)) else {
            let message = alloc::format!(
                "invalid character '{character}' (U+{:04X})",
                character as u32
            );
            return Err(Problem::new(self.line, message));
        };
        self.at += sign.len();
        match *sign {
            "(" | "[" | "{" => self.brackets.push((character, self.line)),
            ")" | "]" | "}" => {
                let open = self.brackets.pop().map(|(open, _)| open);
                let wanted = match character {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                if open != Some(wanted) {
                    let message = match open {
                        None => alloc::format!("unmatched '{character}'"),
                        Some(open) => alloc::format!(
                            "closing parenthesis '{character}' does not match opening parenthesis '{open}'"
                        ),
                    };
                    return Err(Problem::new(self.line, message));
                }
            }
            _ => {}
        }
        self.add(Kind::Sign(sign), start);
        Ok(())
    }

    fn read_number(&mut self) -> Result<(), Problem> {
        let start = self.at;
        let rest = self.rest();
        let bytes = rest.as_bytes();
        let invalid = |line| Problem::new(line, "invalid number");
        let base = match bytes.get(1).map(u8::to_ascii_lowercase) {
            Some(b'x') if bytes[0] == b'0' => 16,
            Some(b'o') if bytes[0] == b'0' => 8,
            Some(b'b') if bytes[0] == b'0' => 2,
            _ => 10,
        };
        if base != 10 {
            let digits = &rest[2..];
            let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let length = digits.find(|c| !is_part(c)).unwrap_or(digits.len());
            let digits = digits[..length].replace('_', "");
            if digits.is_empty() || digits.chars().any(|c| !c.is_digit(base)) {
                return Err(invalid(self.line));
            }
            self.at += 2 + length;
            self.add(Kind::Int(digits.into(), base), start);
            return Ok(());
        }
        let mut end = 0;
        let digits = |end: &mut usize| {
            while bytes
                .get(*end)
                .is_some_and(|byte| byte.is_ascii_digit() || *byte == b'_')
            {
                *end += 1;
            }
        };
        let mut is_float = false;
        digits(&mut end);
        if bytes.get(end) == Some(&b'.') {
            is_float = true;
            end += 1;
            digits(&mut end);
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let mut after = end + 1;
            if matches!(bytes.get(after), Some(b'+' | b'-')) {
                after += 1;
            }
            if bytes.get(after).is_some_and(u8::is_ascii_digit) {
                is_float = true;
                end = after;
                digits(&mut end);
            }
        }
        let is_imaginary = rest[end..].starts_with(['j', 'J']);
        let is_wrong = |place: usize| {
            // Only one of them between two digits.
            bytes[place] == b'_'
                && (!bytes[place + 1..end]
                    .first()
                    .is_some_and(u8::is_ascii_digit)
                    || !bytes[..place].last().is_some_and(u8::is_ascii_digit))
        };
        if (0..end).any(is_wrong) {
            return Err(invalid(self.line));
        }
        let text = rest[..end].replace('_', "");
        // Something like 12abc, but 1if x is fine.
        let after = &rest[end + usize::from(is_imaginary)..];
        if after.starts_with(is_name_start)
            && !["if", "or", "and", "in", "is", "else", "for", "not"]
                .iter()
                .any(|word| after.starts_with(word))
        {
            return Err(Problem::new(self.line, "invalid decimal literal"));
        }
        if is_imaginary {
            self.at += end + 1;
            let number = text.parse().map_err(|_| invalid(self.line))?;
            self.add(Kind::Imaginary(number), start);
            return Ok(());
        }
        let kind = if is_float {
            Kind::Float(text.parse().map_err(|_| invalid(self.line))?)
        } else {
            if text.len() > 1 && text.starts_with('0') && text.bytes().any(|byte| byte != b'0') {
                let message = "leading zeros in decimal integer literals are not permitted; \
                               use an 0o prefix for octal integers";
                return Err(Problem::new(self.line, message));
            }
            Kind::Int(text.as_str().into(), 10)
        };
        self.at += end;
        self.add(kind, start);
        Ok(())
    }

    /// Reads a text with its quotes. The prefix was before that, in small letters.
    fn read_text(&mut self, prefix: &str) -> Result<(), Problem> {
        let start = self.at - prefix.len();
        let first_line = self.line;
        let rest = self.rest();
        let quote = &rest[..1];
        let is_long =
            rest.len() >= 3 && rest[1..].starts_with(quote) && rest[2..].starts_with(quote);
        let end = if is_long { &rest[..3] } else { quote };
        let is_joined = prefix.contains('f');
        let body = &rest[end.len()..];
        let length = text_length(body, end, is_joined).ok_or_else(|| {
            if is_long {
                Problem::unfinished(first_line, "unterminated triple-quoted string literal")
            } else {
                Problem::new(first_line, "unterminated string literal")
            }
        })?;
        let body: Rc<str> = body[..length].replace("\r\n", "\n").into();
        let is_raw = prefix.contains('r');
        let kind = if is_joined {
            Kind::Joined(body.clone(), is_raw)
        } else if prefix.contains('b') {
            if !body.is_ascii() {
                let message = "bytes can only contain ASCII literal characters";
                return Err(Problem::new(first_line, message));
            }
            let bytes = if is_raw {
                body.as_bytes().to_vec()
            } else {
                // Every character stands for the byte with its number.
                let text = without_escapes(&body, true).map_err(|m| Problem::new(first_line, m))?;
                text.chars().map(|c| c as u32 as u8).collect()
            };
            Kind::Bytes(bytes.into())
        } else if is_raw {
            Kind::Text(body.clone())
        } else {
            let text = without_escapes(&body, false).map_err(|m| Problem::new(first_line, m))?;
            Kind::Text(text.into())
        };
        self.at += 2 * end.len() + length;
        self.add(kind, start);
        self.line += body.matches('\n').count() as u32;
        Ok(())
    }
}

/// How long a text is until its quotes end.
fn text_length(body: &str, end: &str, is_joined: bool) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if body.is_char_boundary(at) && body[at..].starts_with(end) {
            return Some(at);
        }
        match bytes[at] {
            b'\\' => at += 1,
            b'\n' if end.len() == 1 => return None,
            b'{' if is_joined => {
                if bytes.get(at + 1) == Some(&b'{') {
                    at += 1;
                } else {
                    at += field_length(&body[at + 1..])?;
                }
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// How long the part between `{` and `}` is. It can have texts with braces in it.
pub fn field_length(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut depth = 0;
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'{' | b'[' | b'(' => depth += 1,
            b'}' if depth == 0 => return Some(at),
            b'}' | b']' | b')' => depth -= 1,
            quote @ (b'"' | b'\'') => {
                let end =
                    if body[at..].len() >= 3 && bytes[at + 1] == quote && bytes[at + 2] == quote {
                        3
                    } else {
                        1
                    };
                let text = &body[at + end..];
                at += 2 * end + text_length(text, &body[at..at + end], false)? - 1;
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// Replaces `\n` and the like by what they stand for.
pub fn without_escapes(text: &str, is_bytes: bool) -> Result<String, String> {
    if !text.contains('\\') {
        return Ok(text.into());
    }
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('\\') {
        result.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let Some(first) = rest.chars().next() else {
            result.push('\\');
            break;
        };
        rest = &rest[first.len_utf8()..];
        let mut number = |count: usize| {
            let digits = rest
                .get(..count)
                .filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()));
            let number = digits.and_then(|digits| u32::from_str_radix(digits, 16).ok());
            let number = number.ok_or_else(|| alloc::format!("truncated \\{first} escape"))?;
            rest = &rest[count..];
            char::from_u32(number).ok_or_else(|| String::from("illegal Unicode character"))
        };
        match first {
            '\n' => {}
            '\\' | '\'' | '"' => result.push(first),
            'n' => result.push('\n'),
            't' => result.push('\t'),
            'r' => result.push('\r'),
            'a' => result.push('\u{7}'),
            'b' => result.push('\u{8}'),
            'f' => result.push('\u{C}'),
            'v' => result.push('\u{B}'),
            'x' => {
                let character = number(2)?;
                result.push(character);
            }
            'u' if !is_bytes => {
                let character = number(4)?;
                result.push(character);
            }
            'U' if !is_bytes => {
                let character = number(8)?;
                result.push(character);
            }
            '0'..='7' => {
                let mut value = first as u32 - '0' as u32;
                for _ in 0..2 {
                    let Some(digit) = rest.chars().next().and_then(|c| c.to_digit(8)) else {
                        break;
                    };
                    value = value * 8 + digit;
                    rest = &rest[1..];
                }
                result.push(char::from_u32(value).unwrap_or('\0'));
            }
            other => {
                result.push('\\');
                result.push(other);
            }
        }
    }
    result.push_str(rest);
    Ok(result)
}

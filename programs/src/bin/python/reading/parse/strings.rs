//! The parts of f-strings.

use super::{Parser, Result};
use crate::reading::tokens::{self, Problem};
use crate::reading::tree::Piece;
use alloc::string::String;
use alloc::vec::Vec;

impl Parser<'_> {
    /// Splits what is between the quotes of an f-string.
    pub(super) fn joined(&mut self, text: &str, is_raw: bool) -> Result<Vec<Piece>> {
        self.pieces(text, is_raw, false)
    }

    /// `is_format` is for what comes after a colon, where braces are never doubled.
    fn pieces(&mut self, text: &str, is_raw: bool, is_format: bool) -> Result<Vec<Piece>> {
        let line = self.line();
        let mut pieces = Vec::new();
        let mut plain = String::new();
        let mut rest = text;
        while let Some(at) = rest.find(['{', '}', '\\']) {
            plain.push_str(&rest[..at]);
            let found = rest.as_bytes()[at];
            rest = &rest[at..];
            let length = rest.chars().nth(1).map_or(1, |next| 1 + next.len_utf8());
            if found == b'\\' {
                // \N{...} is not supported, so braces after this are fields.
                let length = if rest[1..].starts_with(['{', '}']) {
                    1
                } else {
                    length
                };
                plain.push_str(&rest[..length]);
                rest = &rest[length..];
                continue;
            }
            let is_double = rest.as_bytes().get(1) == Some(&found);
            if is_double && !is_format {
                plain.push(found as char);
                rest = &rest[2..];
                continue;
            }
            if found == b'}' {
                let message = "f-string: single '}' is not allowed";
                return Err(Problem::new(line, message));
            }
            let length = tokens::field_length(&rest[1..])
                .ok_or_else(|| Problem::new(line, "f-string: expecting '}'"))?;
            add_plain(&mut pieces, &mut plain, is_raw, line)?;
            let field = &rest[1..=length];
            rest = &rest[length + 2..];
            self.field(field, is_raw, &mut pieces)?;
        }
        plain.push_str(rest);
        add_plain(&mut pieces, &mut plain, is_raw, line)?;
        Ok(pieces)
    }

    /// What is between braces: an expression, and maybe `=`, `!r` and `:format`.
    fn field(&mut self, field: &str, is_raw: bool, pieces: &mut Vec<Piece>) -> Result<()> {
        let line = self.line();
        let end = expression_end(field);
        let (source, mut after) = field.split_at(end);
        if source.trim().is_empty() {
            let message = "f-string: valid expression required before '}'";
            return Err(Problem::new(line, message));
        }
        let mut shows_source = false;
        if let Some(rest) = after.strip_prefix('=') {
            shows_source = true;
            let space = rest.len() - rest.trim_start().len();
            let text = alloc::format!("{source}={}", &rest[..space]);
            pieces.push(Piece::Text(text.into()));
            after = &rest[space..];
        }
        let mut conversion = None;
        if let Some(rest) = after.strip_prefix('!') {
            conversion = rest.chars().next().filter(|c| "rsa".contains(*c));
            if conversion.is_none() {
                let message = "f-string: invalid conversion character: expected 's', 'r', or 'a'";
                return Err(Problem::new(line, message));
            }
            after = rest[1..].trim_start();
        }
        let format = match after.strip_prefix(':') {
            Some(format) => self.deeper(|parser| parser.pieces(format, is_raw, true))?,
            None if after.is_empty() => Vec::new(),
            None => return Err(Problem::new(line, "f-string: expecting '}'")),
        };
        if shows_source && conversion.is_none() && format.is_empty() {
            conversion = Some('r');
        }
        // Brackets let it go over several lines.
        let source = alloc::format!("({source})");
        let mut inner = Parser::new(&source, self.scopes).map_err(|mut problem| {
            problem.line = line;
            problem.message.insert_str(0, "f-string: ");
            problem
        })?;
        inner.depth = self.depth;
        for token in &mut inner.tokens {
            token.line += line - 1;
        }
        let value = inner.star_expressions().and_then(|value| {
            inner.take_newline();
            match inner.kind() {
                tokens::Kind::End => Ok(value),
                _ => Err(inner.invalid()),
            }
        });
        let value = value.map_err(|mut problem| {
            problem.is_unfinished = false;
            problem.message.insert_str(0, "f-string: ");
            problem
        })?;
        self.scopes = inner.scopes;
        pieces.push(Piece::Value {
            value,
            conversion,
            format,
        });
        Ok(())
    }
}

fn add_plain(pieces: &mut Vec<Piece>, plain: &mut String, is_raw: bool, line: u32) -> Result<()> {
    if plain.is_empty() {
        return Ok(());
    }
    let text = core::mem::take(plain);
    let text = if is_raw {
        text
    } else {
        tokens::without_escapes(&text, false).map_err(|message| Problem::new(line, message))?
    };
    pieces.push(Piece::Text(text.into()));
    Ok(())
}

/// Where the expression ends: at `=`, `!` or `:` that are not in brackets or texts.
fn expression_end(field: &str) -> usize {
    let bytes = field.as_bytes();
    let mut depth = 0;
    let mut at = 0;
    let mut has_lambda = false;
    while at < bytes.len() {
        let next = bytes.get(at + 1).copied();
        match bytes[at] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            quote @ (b'"' | b'\'') => {
                at += 1;
                while at < bytes.len() && bytes[at] != quote {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
            }
            b'!' if depth == 0 && next != Some(b'=') => return at,
            b'!' | b'<' | b'>' if next == Some(b'=') => at += 1,
            b'=' if next == Some(b'=') => at += 1,
            b'=' if depth == 0 => return at,
            b'l' if field.is_char_boundary(at) && field[at..].starts_with("lambda ") => {
                has_lambda = depth == 0;
            }
            b':' if depth == 0 && !has_lambda => return at,
            _ => {}
        }
        at += 1;
    }
    field.len()
}

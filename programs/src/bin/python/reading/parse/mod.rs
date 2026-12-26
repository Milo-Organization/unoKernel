//! Makes statements out of tokens.

mod compound;
mod simple;
use simple::check_target;

mod expressions;
mod patterns;
mod strings;

use super::tokens::{self, Kind, Problem, Token};
use super::tree::{Block, Expression, Name};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

type Result<T> = core::result::Result<T, Problem>;

/// Deeper than this, and there would be no more room on the stack.
const DEEPEST: usize = 90;

pub struct Parser<'a> {
    text: &'a str,
    tokens: Vec<Token>,
    at: usize,
    /// The number of the next function, class or comprehension.
    scopes: usize,
    depth: usize,
    /// Those of the function whose parameters are being read.
    annotations: Vec<(Name, Rc<str>)>,
}

/// A whole file, or what someone has typed. Also returns how many scopes there are.
pub fn parse(text: &str) -> Result<(Block, usize)> {
    let mut parser = Parser::new(text, 1)?;
    let mut block = Vec::new();
    while parser.kind() != &Kind::End {
        parser.statement(&mut block)?;
    }
    Ok((block, parser.scopes))
}

/// Only one expression, for `eval`.
pub fn parse_expression(text: &str) -> Result<(Expression, usize)> {
    let mut parser = Parser::new(text.trim(), 1)?;
    let expression = parser.expressions()?;
    parser.take_newline();
    if parser.kind() != &Kind::End {
        return Err(parser.invalid());
    }
    Ok((expression, parser.scopes))
}

impl<'a> Parser<'a> {
    fn new(text: &'a str, scopes: usize) -> Result<Self> {
        Ok(Self {
            text,
            tokens: tokens::read(text)?,
            at: 0,
            scopes,
            depth: 0,
            annotations: Vec::new(),
        })
    }

    fn kind(&self) -> &Kind {
        &self.tokens[self.at].kind
    }

    fn line(&self) -> u32 {
        self.tokens[self.at].line
    }

    fn skip(&mut self) {
        // The last token is the end, which stays.
        self.at = (self.at + 1).min(self.tokens.len() - 1);
    }

    fn problem(&self, message: impl Into<String>) -> Problem {
        let mut problem = Problem::new(self.line(), message);
        problem.is_unfinished = self.kind() == &Kind::End;
        problem
    }

    fn invalid(&self) -> Problem {
        let mut problem = match self.kind() {
            Kind::Indent => self.problem("unexpected indent"),
            Kind::Dedent => self.problem("unexpected unindent"),
            _ => self.problem("invalid syntax"),
        };
        problem.is_indentation = matches!(self.kind(), Kind::Indent | Kind::Dedent);
        problem
    }

    fn is_sign(&self, sign: &str) -> bool {
        matches!(self.kind(), Kind::Sign(found) if *found == sign)
    }

    fn is_word(&self, word: &str) -> bool {
        matches!(self.kind(), Kind::Keyword(found) if *found == word)
    }

    /// Goes past this sign if it is the next token.
    fn take_sign(&mut self, sign: &str) -> bool {
        let is_it = self.is_sign(sign);
        if is_it {
            self.skip();
        }
        is_it
    }

    fn take_word(&mut self, word: &str) -> bool {
        let is_it = self.is_word(word);
        if is_it {
            self.skip();
        }
        is_it
    }

    fn take_newline(&mut self) -> bool {
        let is_it = self.kind() == &Kind::Newline;
        if is_it {
            self.skip();
        }
        is_it
    }

    fn need_sign(&mut self, sign: &str) -> Result<()> {
        if self.take_sign(sign) {
            return Ok(());
        }
        Err(match sign {
            ":" => self.problem("expected ':'"),
            _ => self.invalid(),
        })
    }

    fn name(&mut self) -> Result<Name> {
        let Kind::Name(name) = self.kind() else {
            return Err(self.invalid());
        };
        let name = name.clone();
        self.skip();
        Ok(name)
    }

    fn new_scope(&mut self) -> usize {
        self.scopes += 1;
        self.scopes - 1
    }

    fn deeper<T>(&mut self, action: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth >= DEEPEST {
            return Err(self.problem("too many nested parentheses"));
        }
        self.depth += 1;
        let result = action(self);
        self.depth -= 1;
        result
    }
}

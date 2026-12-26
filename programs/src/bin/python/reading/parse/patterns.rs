//! `match`, and the patterns after `case`.

use super::{Parser, Result};
use crate::reading::tokens::Kind;
use crate::reading::tree::{Case, Expression, ExpressionKind, Pattern, StatementKind};
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

impl Parser<'_> {
    /// `match` is only special if a block of cases follows. Otherwise, this returns
    /// nothing, and it is a name like any other.
    pub(super) fn match_statement(&mut self) -> Result<Option<StatementKind>> {
        let start = self.at;
        self.skip();
        let subject = self.expressions();
        let Ok(subject) = subject else {
            self.at = start;
            return Ok(None);
        };
        let follows = |parser: &Self, place: usize| parser.tokens.get(parser.at + place).cloned();
        let is_match = self.is_sign(":")
            && follows(self, 1).is_some_and(|token| token.kind == Kind::Newline)
            && follows(self, 2).is_some_and(|token| token.kind == Kind::Indent)
            && follows(self, 3)
                .is_some_and(|token| matches!(token.kind, Kind::Name(name) if &*name == "case"));
        if !is_match {
            self.at = start;
            return Ok(None);
        }
        for _ in 0..3 {
            self.skip();
        }
        let mut cases = Vec::new();
        while self.kind() != &Kind::Dedent {
            if !matches!(self.kind(), Kind::Name(name) if &**name == "case") {
                return Err(self.invalid());
            }
            self.skip();
            let pattern = self.open_pattern()?;
            let condition = if self.take_word("if") {
                Some(self.named_expression()?)
            } else {
                None
            };
            cases.push(Case {
                pattern,
                condition,
                body: self.block()?,
            });
        }
        self.skip();
        Ok(Some(StatementKind::Match(subject, cases)))
    }

    /// Commas make a sequence, also without brackets.
    fn open_pattern(&mut self) -> Result<Pattern> {
        let first = self.star_pattern()?;
        if !self.is_sign(",") {
            if matches!(first, Pattern::Star(_)) {
                return Err(self.invalid());
            }
            return Ok(first);
        }
        let mut all = vec![first];
        while self.take_sign(",") {
            if self.is_sign(":") || self.is_word("if") {
                break;
            }
            all.push(self.star_pattern()?);
        }
        Ok(Pattern::Sequence(all))
    }

    fn star_pattern(&mut self) -> Result<Pattern> {
        if self.take_sign("*") {
            let name = self.name()?;
            return Ok(Pattern::Star((&*name != "_").then_some(name)));
        }
        self.pattern()
    }

    fn pattern(&mut self) -> Result<Pattern> {
        self.deeper(|parser| {
            let first = parser.closed_pattern()?;
            let mut pattern = first;
            if parser.is_sign("|") {
                let mut all = vec![pattern];
                while parser.take_sign("|") {
                    all.push(parser.closed_pattern()?);
                }
                pattern = Pattern::Or(all);
            }
            if parser.take_word("as") {
                let name = parser.name()?;
                pattern = Pattern::As(Box::new(pattern), name);
            }
            Ok(pattern)
        })
    }

    fn closed_pattern(&mut self) -> Result<Pattern> {
        let line = self.line();
        match self.kind().clone() {
            Kind::Keyword("None" | "True" | "False") => {
                Ok(Pattern::Same(self.binary_expression(1)?))
            }
            Kind::Int(..) | Kind::Float(_) | Kind::Text(_) | Kind::Bytes(_) | Kind::Sign("-") => {
                // There is no pattern with `|` in a number, so that ends it.
                Ok(Pattern::Value(self.binary_expression(5)?))
            }
            Kind::Sign(open @ ("(" | "[")) => {
                self.skip();
                let end = if open == "(" { ")" } else { "]" };
                let mut all = Vec::new();
                let mut has_comma = open == "[";
                while !self.is_sign(end) {
                    all.push(self.star_pattern()?);
                    if !self.take_sign(",") {
                        break;
                    }
                    has_comma = true;
                }
                self.need_sign(end)?;
                if !has_comma && all.len() == 1 && !matches!(all[0], Pattern::Star(_)) {
                    return Ok(all.remove(0));
                }
                Ok(Pattern::Sequence(all))
            }
            Kind::Sign("{") => self.mapping_pattern(),
            Kind::Name(name) => {
                self.skip();
                if !self.is_sign(".") && !self.is_sign("(") {
                    return Ok(Pattern::Any((&*name != "_").then_some(name)));
                }
                let mut value = Expression {
                    line,
                    kind: ExpressionKind::Name(name),
                };
                while self.take_sign(".") {
                    value = Expression {
                        line,
                        kind: ExpressionKind::Attribute(Box::new(value), self.name()?),
                    };
                }
                if self.take_sign("(") {
                    return self.class_pattern(value);
                }
                Ok(Pattern::Value(value))
            }
            _ => Err(self.invalid()),
        }
    }

    fn mapping_pattern(&mut self) -> Result<Pattern> {
        self.skip();
        let mut items = Vec::new();
        let mut rest = None;
        while !self.is_sign("}") {
            if self.take_sign("**") {
                rest = Some(self.name()?);
            } else {
                let key = self.binary_expression(5)?;
                self.need_sign(":")?;
                items.push((key, self.pattern()?));
            }
            if !self.take_sign(",") {
                break;
            }
        }
        self.need_sign("}")?;
        Ok(Pattern::Mapping(items, rest))
    }

    fn class_pattern(&mut self, class: Expression) -> Result<Pattern> {
        let mut positional = Vec::new();
        let mut named = Vec::new();
        while !self.is_sign(")") {
            if let Kind::Name(name) = self.kind()
                && matches!(self.tokens[self.at + 1].kind, Kind::Sign("="))
            {
                let name = name.clone();
                self.skip();
                self.skip();
                named.push((name, self.pattern()?));
            } else if named.is_empty() {
                positional.push(self.pattern()?);
            } else {
                return Err(self.invalid());
            }
            if !self.take_sign(",") {
                break;
            }
        }
        self.need_sign(")")?;
        Ok(Pattern::Class(class, positional, named))
    }
}

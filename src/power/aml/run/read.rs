//! Reads names, numbers and lengths, and finds what names stand for.

use super::{Cursor, Frame, Path, code};
use crate::power::aml::names::{Kind, Name, NodeId, ROOT};
use crate::power::aml::{Hardware, Machine, Problem};

impl<H: Hardware> Machine<'_, H> {
    pub(crate) fn peek(&self, c: &Cursor) -> Result<u8, Problem> {
        self.code.get(c.at).copied().ok_or(Problem::Damaged)
    }

    pub(crate) fn byte(&self, c: &mut Cursor) -> Result<u8, Problem> {
        let byte = self.peek(c)?;
        c.at += 1;
        Ok(byte)
    }

    pub(super) fn number(&self, c: &mut Cursor, size: usize) -> Result<u64, Problem> {
        let bytes = self.code.get(c.at..c.at + size).ok_or(Problem::Damaged)?;
        c.at += size;
        let bytes = bytes.iter().rev();
        Ok(bytes.fold(0, |number, &byte| number << 8 | u64::from(byte)))
    }

    /// The two upper bits of the first byte say how many more there are.
    pub(crate) fn length(&self, c: &mut Cursor) -> Result<u32, Problem> {
        let first = u32::from(self.byte(c)?);
        let count = first >> 6;
        if count == 0 {
            return Ok(first);
        }
        let rest = self.number(c, count as usize)? as u32;
        Ok(first & 0xF | rest << 4)
    }

    /// Skips something that says how long it is, and returns what is inside.
    pub(crate) fn package(&self, c: &mut Cursor) -> Result<Cursor, Problem> {
        let start = c.at;
        let end = start + self.length(c)? as usize;
        if end < c.at || end > self.code.len() {
            return Err(Problem::Damaged);
        }
        let inside = Cursor { at: c.at, end };
        c.at = end;
        Ok(inside)
    }

    pub(crate) fn segment(&self, c: &mut Cursor) -> Result<Name, Problem> {
        let name = self.code.get(c.at..c.at + 4).ok_or(Problem::Damaged)?;
        if !name
            .iter()
            .all(|byte| matches!(byte, b'A'..=b'Z' | b'0'..=b'9' | b'_'))
        {
            return Err(Problem::Damaged);
        }
        c.at += 4;
        Ok([name[0], name[1], name[2], name[3]])
    }

    pub(crate) fn path(&self, c: &mut Cursor) -> Result<Path, Problem> {
        let mut path = Path {
            is_absolute: false,
            up: 0,
            first: 0,
            count: 1,
        };
        if self.peek(c)? == b'\\' {
            path.is_absolute = true;
            c.at += 1;
        }
        while self.peek(c)? == b'^' {
            path.up += 1;
            c.at += 1;
        }
        match self.peek(c)? {
            code::ZERO => {
                path.count = 0;
                c.at += 1;
            }
            code::TWO_PARTS => {
                path.count = 2;
                c.at += 1;
            }
            code::MANY_PARTS => {
                c.at += 1;
                path.count = self.byte(c)?.into();
            }
            _ => {}
        }
        path.first = c.at;
        for _ in 0..path.count {
            self.segment(c)?;
        }
        Ok(path)
    }

    pub(super) fn part(&self, path: &Path, place: usize) -> Result<Name, Problem> {
        let at = path.first + place * 4;
        self.segment(&mut Cursor { at, end: at + 4 })
    }

    pub(super) fn start_of(&self, path: &Path, scope: NodeId) -> Result<NodeId, Problem> {
        let mut scope = if path.is_absolute { ROOT } else { scope };
        for _ in 0..path.up {
            scope = self.names.parent(scope).ok_or(Problem::NotFound)?;
        }
        Ok(scope)
    }

    pub(super) fn resolve(&self, path: &Path, scope: NodeId) -> Result<NodeId, Problem> {
        let start = self.start_of(path, scope)?;
        if path.count == 1 && !path.is_absolute && path.up == 0 {
            let name = self.part(path, 0)?;
            return self.names.search(start, name).ok_or(Problem::NotFound);
        }
        (0..path.count).try_fold(start, |scope, place| {
            let name = self.part(path, place)?;
            self.names.child(scope, name).ok_or(Problem::NotFound)
        })
    }

    pub(crate) fn resolve_path(&self, at: u32, scope: NodeId) -> Result<NodeId, Problem> {
        let at = at as usize;
        let path = self.path(&mut Cursor { at, end: at })?;
        self.resolve(&path, scope)
    }

    /// Adds something with a new name.
    pub(super) fn define(
        &mut self,
        path: &Path,
        frame: &Frame,
        kind: Kind,
    ) -> Result<NodeId, Problem> {
        let last = path.count.checked_sub(1).ok_or(Problem::Damaged)?;
        let start = self.start_of(path, frame.scope)?;
        let scope = (0..last).try_fold(start, |scope, place| {
            let name = self.part(path, place)?;
            self.names.child(scope, name).ok_or(Problem::NotFound)
        })?;
        let name = self.part(path, last)?;
        // The first table that has something wins.
        if frame.is_loading
            && let Some(old) = self.names.child(scope, name)
        {
            return Ok(old);
        }
        self.names.add(scope, name, kind)
    }
}

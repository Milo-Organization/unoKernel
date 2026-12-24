"""Finds things in texts that follow a pattern."""

import _re
from enum import IntFlag as _IntFlag


class RegexFlag(_IntFlag):
    NOFLAG = 0
    IGNORECASE = I = 2
    LOCALE = L = 4
    MULTILINE = M = 8
    DOTALL = S = 16
    UNICODE = U = 32
    VERBOSE = X = 64
    DEBUG = 128
    ASCII = A = 256

    def __repr__(self):
        return '|'.join([f're.{name}' for name, flag in _NAMES if self & flag]) or 're.NOFLAG'

    __str__ = __repr__


NOFLAG = RegexFlag.NOFLAG
I = IGNORECASE = RegexFlag.I
L = LOCALE = RegexFlag.L
M = MULTILINE = RegexFlag.M
S = DOTALL = RegexFlag.S
U = UNICODE = RegexFlag.U
X = VERBOSE = RegexFlag.X
A = ASCII = RegexFlag.A
_ALL = 1 << 62


class PatternError(Exception):
    def __init__(self, msg, pattern=None, pos=None):
        self.msg = msg
        self.pattern = pattern
        self.pos = pos
        if pattern is not None and pos is not None:
            msg = f'{msg} at position {pos}'
        super().__init__(msg)


error = PatternError


class Match:
    def __init__(self, pattern, string, spans, pos, endpos):
        self.re = pattern
        self.string = string
        self._spans = spans
        self.pos = pos
        self.endpos = endpos

    def _group(self, group):
        if isinstance(group, str):
            group = self.re.groupindex.get(group, -1)
        if not 0 <= group <= self.re.groups:
            raise IndexError('no such group')
        return group

    def span(self, group=0):
        group = self._group(group) * 2
        return self._spans[group], self._spans[group + 1]

    def start(self, group=0):
        return self.span(group)[0]

    def end(self, group=0):
        return self.span(group)[1]

    def _text(self, group, default=None):
        start, end = self.span(group)
        return default if start < 0 or end < 0 else self.string[start:end]

    def group(self, *groups):
        if not groups:
            return self.string[self._spans[0]:self._spans[1]]
        if len(groups) == 1:
            return self._text(groups[0])
        return tuple([self._text(group) for group in groups])

    def __getitem__(self, group):
        return self._text(group)

    def groups(self, default=None):
        return tuple([self._text(group, default) for group in range(1, self.re.groups + 1)])

    def groupdict(self, default=None):
        return {name: self._text(group, default) for name, group in self.re.groupindex.items()}

    def expand(self, template):
        return _fill(_template(self.re, template), self)

    @property
    def lastindex(self):
        last, end = None, -1
        for group in range(1, self.re.groups + 1):
            if self._spans[group * 2 + 1] > end:
                last, end = group, self._spans[group * 2 + 1]
        return last

    @property
    def lastgroup(self):
        last = self.lastindex
        return next((name for name, group in self.re.groupindex.items() if group == last), None)

    @property
    def regs(self):
        return tuple([self.span(group) for group in range(self.re.groups + 1)])

    def __repr__(self):
        return f'<re.Match object; span={self.span()!r}, match={self.group()!r}>'


class Pattern:
    def __init__(self, pattern, program, groups, names, flags):
        self.pattern = pattern
        self._program = program
        self.groups = groups
        self.groupindex = dict(names)
        self.flags = flags

    def _find(self, string, pos, endpos, mode, most):
        if isinstance(string, str) != isinstance(self.pattern, str):
            if not isinstance(string, (str, bytes)):
                raise TypeError(f'expected string or bytes-like object, got {type(string).__name__!r}')
            kinds = ('string', 'bytes-like') if isinstance(self.pattern, str) else ('bytes', 'string')
            raise TypeError(f'cannot use a {kinds[0]} pattern on a {kinds[1]} object')
        if endpos is None:
            endpos = len(string)
        return [Match(self, string, spans, pos, endpos)
                for spans in _re.find(self._program, string, pos, endpos, mode, most)]

    def _one(self, string, pos, endpos, mode):
        found = self._find(string, pos, endpos, mode, 1)
        return found[0] if found else None

    def search(self, string, pos=0, endpos=None):
        return self._one(string, pos, endpos, 0)

    def match(self, string, pos=0, endpos=None):
        return self._one(string, pos, endpos, 1)

    def fullmatch(self, string, pos=0, endpos=None):
        return self._one(string, pos, endpos, 2)

    def finditer(self, string, pos=0, endpos=None):
        return iter(self._find(string, pos, endpos, 0, _ALL))

    def findall(self, string, pos=0, endpos=None):
        empty = string[:0]
        found = self._find(string, pos, endpos, 0, _ALL)
        if self.groups == 0:
            return [one.group() for one in found]
        if self.groups == 1:
            return [one._text(1, empty) for one in found]
        return [one.groups(empty) for one in found]

    def split(self, string, maxsplit=0):
        parts = []
        last = 0
        for one in self._find(string, 0, None, 0, maxsplit or _ALL) if maxsplit >= 0 else ():
            parts.append(string[last:one.start()])
            parts.extend(one.groups())
            last = one.end()
        parts.append(string[last:])
        return parts

    def subn(self, repl, string, count=0):
        if not callable(repl):
            template = _template(self, repl)
            if len(template) == 1 and not isinstance(template[0], int):
                text = template[0]
                repl = lambda one: text
            else:
                repl = lambda one: _fill(template, one)
        parts = []
        last = 0
        found = self._find(string, 0, None, 0, count or _ALL)
        for one in found:
            parts.append(string[last:one.start()])
            parts.append(repl(one))
            last = one.end()
        parts.append(string[last:])
        return string[:0].join(parts), len(found)

    def sub(self, repl, string, count=0):
        return self.subn(repl, string, count)[0]

    def __repr__(self):
        flags = self.flags & ~32 if isinstance(self.pattern, str) else self.flags
        names = '|'.join([f're.{name}' for name, flag in _NAMES if flags & flag])
        return f're.compile({self.pattern!r}{", " + names if names else ""})'

    def __eq__(self, other):
        return isinstance(other, Pattern) and (self.pattern, self.flags) == (other.pattern, other.flags)

    def __hash__(self):
        return hash((self.pattern, self.flags))


_NAMES = [('IGNORECASE', 2), ('MULTILINE', 8), ('DOTALL', 16), ('VERBOSE', 64), ('ASCII', 256)]
_ESCAPES = {'n': '\n', 't': '\t', 'r': '\r', 'a': '\a', 'b': '\b', 'f': '\f', 'v': '\v', '\\': '\\'}


def _template(pattern, repl):
    """Splits the new text into texts and numbers of groups."""
    is_bytes = isinstance(repl, bytes)
    if is_bytes:
        repl = repl.decode('latin-1')
    parts = []
    text = ''
    at = 0

    def group(name, at):
        if name.isdigit():
            number = int(name)
        elif name in pattern.groupindex:
            number = pattern.groupindex[name]
        elif not name.isidentifier():
            raise PatternError(f'bad character in group name {name!r}', repl, at)
        else:
            raise IndexError(f'unknown group name {name!r}')
        if number > pattern.groups:
            raise PatternError(f'invalid group reference {number}', repl, at)
        return number
    while True:
        place = repl.find('\\', at)
        if place < 0:
            break
        text += repl[at:place]
        letter = repl[place + 1:place + 2]
        at = place + 2
        number = None
        if letter == 'g':
            end = repl.find('>', at)
            if repl[at:at + 1] != '<':
                raise PatternError('missing <', repl, at)
            if end < 0:
                raise PatternError('missing >, unterminated name', repl, at + 1)
            number = group(repl[at + 1:end], at + 1)
            at = end + 1
        elif letter == '0':
            digits = letter
            while len(digits) < 3 and repl[at:at + 1] in tuple('01234567'):
                digits += repl[at]
                at += 1
            text += chr(int(digits, 8))
        elif letter.isdigit():
            digits = letter
            if repl[at:at + 1].isdigit():
                digits += repl[at]
                at += 1
            number = group(digits, place + 1)
        elif letter in _ESCAPES:
            text += _ESCAPES[letter]
        elif letter.isalpha() or not letter:
            what = f'\\{letter}' if letter else '(end of pattern)'
            raise PatternError(f'bad escape {what}', repl, place)
        else:
            text += '\\' + letter
        if number is not None:
            if text:
                parts.append(text)
            parts.append(number)
            text = ''
    text += repl[at:]
    if text or not parts:
        parts.append(text)
    return [part.encode('latin-1') if is_bytes and isinstance(part, str) else part for part in parts]


def _fill(template, match):
    empty = match.string[:0]
    return empty.join([match._text(part, empty) if isinstance(part, int) else part for part in template])


_known = {}


def compile(pattern, flags=0):
    if isinstance(pattern, Pattern):
        if flags:
            raise ValueError('cannot process flags argument with a compiled pattern')
        return pattern
    flags = int(flags)
    key = type(pattern), pattern, flags
    known = _known.get(key)
    if known is None:
        if not isinstance(pattern, (str, bytes)):
            raise TypeError('first argument must be string or compiled pattern')
        result = _re.compile(pattern, flags)
        if len(result) == 2:
            raise PatternError(result[0], pattern, result[1])
        known = Pattern(pattern, *result)
        if len(_known) >= 500:
            _known.clear()
        _known[key] = known
    return known


def purge():
    _known.clear()


def search(pattern, string, flags=0):
    return compile(pattern, flags).search(string)


def match(pattern, string, flags=0):
    return compile(pattern, flags).match(string)


def fullmatch(pattern, string, flags=0):
    return compile(pattern, flags).fullmatch(string)


def findall(pattern, string, flags=0):
    return compile(pattern, flags).findall(string)


def finditer(pattern, string, flags=0):
    return compile(pattern, flags).finditer(string)


def split(pattern, string, maxsplit=0, flags=0):
    return compile(pattern, flags).split(string, maxsplit)


def sub(pattern, repl, string, count=0, flags=0):
    return compile(pattern, flags).sub(repl, string, count)


def subn(pattern, repl, string, count=0, flags=0):
    return compile(pattern, flags).subn(repl, string, count)


_SPECIAL = {ord(one): '\\' + one for one in '()[]{}?*+-|^$\\.&~# \t\n\r\v\f'}


def escape(pattern):
    if isinstance(pattern, bytes):
        return pattern.decode('latin-1').translate(_SPECIAL).encode('latin-1')
    return pattern.translate(_SPECIAL)

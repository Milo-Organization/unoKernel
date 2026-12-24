"""Puts texts into lines of a certain length."""

import re as _re


class TextWrapper:
    def __init__(self, width=70, initial_indent='', subsequent_indent='', expand_tabs=True,
                 replace_whitespace=True, fix_sentence_endings=False, break_long_words=True,
                 drop_whitespace=True, break_on_hyphens=True, tabsize=8, *, max_lines=None,
                 placeholder=' [...]'):
        self.width = width
        self.initial_indent = initial_indent
        self.subsequent_indent = subsequent_indent
        self.expand_tabs = expand_tabs
        self.replace_whitespace = replace_whitespace
        self.break_long_words = break_long_words
        self.drop_whitespace = drop_whitespace
        self.break_on_hyphens = break_on_hyphens
        self.tabsize = tabsize
        self.max_lines = max_lines
        self.placeholder = placeholder

    def _pieces(self, text):
        if self.expand_tabs:
            text = text.expandtabs(self.tabsize)
        if self.replace_whitespace:
            text = _re.sub(r'[\t\n\v\f\r]', ' ', text)
        pieces = [piece for piece in _re.split(r'(\s+)', text) if piece]
        if not self.break_on_hyphens:
            return pieces
        result = []
        for piece in pieces:
            result += [part for part in _re.split(r'(?<=[^\W\d_]-)(?=[^\W\d_]{2})', piece) if part]
        return result

    def wrap(self, text):
        if self.width <= 0:
            raise ValueError(f'invalid width {self.width!r} (must be > 0)')
        pieces = self._pieces(text)[::-1]
        lines = []
        while pieces:
            indent = self.subsequent_indent if lines else self.initial_indent
            width = self.width - len(indent)
            if self.drop_whitespace and pieces[-1].isspace() and lines:
                pieces.pop()
                if not pieces:
                    break
            now, length = [], 0
            while pieces and length + len(pieces[-1]) <= width:
                length += len(pieces[-1])
                now.append(pieces.pop())
            if pieces and len(pieces[-1]) > width:
                room = max(width - length, 1 if not now else 0)
                if self.break_long_words and room > 0:
                    piece = pieces.pop()
                    now.append(piece[:room])
                    length += room
                    if piece[room:]:
                        pieces.append(piece[room:])
                elif not now:
                    now.append(pieces.pop())
            if self.drop_whitespace and now and now[-1].isspace():
                length -= len(now.pop())
            if not now:
                continue
            is_last = self.max_lines is not None and len(lines) + 1 == self.max_lines
            left = [piece for piece in pieces if not piece.isspace()]
            if is_last and left:
                while now and length + len(self.placeholder) > width:
                    length -= len(now.pop())
                if now and now[-1].isspace():
                    now.pop()
                lines.append(indent + ''.join(now) + (self.placeholder if now else self.placeholder.lstrip()))
                break
            lines.append(indent + ''.join(now))
        return lines

    def fill(self, text):
        return '\n'.join(self.wrap(text))


def wrap(text, width=70, **named):
    return TextWrapper(width=width, **named).wrap(text)


def fill(text, width=70, **named):
    return TextWrapper(width=width, **named).fill(text)


def shorten(text, width, **named):
    return TextWrapper(width=width, max_lines=1, **named).fill(' '.join(text.strip().split()))


def dedent(text):
    lines = [line if line.strip() else '' for line in text.split('\n')]
    indent = None
    for line in lines:
        if not line:
            continue
        own = line[:len(line) - len(line.lstrip())]
        if indent is None:
            indent = own
        while not own.startswith(indent):
            indent = indent[:-1]
    return '\n'.join([line[len(indent or ''):] for line in lines])


def indent(text, prefix, predicate=None):
    if predicate is None:
        predicate = str.strip
    return ''.join([prefix + line if predicate(line) else line for line in text.splitlines(True)])

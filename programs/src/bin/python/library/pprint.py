"""Shows big values on several lines."""

import io as _io
import sys as _sys


class PrettyPrinter:
    def __init__(self, indent=1, width=80, depth=None, stream=None, *, compact=False, sort_dicts=True,
                 underscore_numbers=False):
        self._indent = indent
        self._width = width
        self._depth = depth
        self._stream = stream
        self._compact = compact
        self._sorts = sort_dicts
        self._underscores = underscore_numbers

    def pprint(self, object):
        (self._stream or _sys.stdout).write(self.pformat(object) + '\n')

    def pformat(self, object):
        return self._show(object, 0, 0, 0)

    def _pairs(self, value):
        pairs = list(value.items())
        if self._sorts:
            try:
                pairs.sort(key=lambda pair: pair[0])
            except TypeError:
                pairs.sort(key=lambda pair: (str(type(pair[0])), id(pair[0])))
        return pairs

    def _line(self, value, level):
        """Everything on one line."""
        kind = type(value)
        if kind in (list, tuple, dict, set, frozenset) and value and self._depth is not None \
                and level >= self._depth:
            return {list: '[...]', tuple: '(...)', dict: '{...}', set: '{...}'}.get(kind, '...')
        level += 1
        if kind is dict:
            return '{' + ', '.join([f'{self._line(key, level)}: {self._line(one, level)}'
                                    for key, one in self._pairs(value)]) + '}'
        if kind is list:
            return '[' + ', '.join([self._line(one, level) for one in value]) + ']'
        if kind is tuple:
            return '(' + ', '.join([self._line(one, level) for one in value]) + (',)' if len(value) == 1 else ')')
        if kind is int and self._underscores:
            return f'{value:_d}'
        return repr(value)

    def _show(self, value, indent, allowance, level):
        text = self._line(value, level)
        kind = type(value)
        if len(text) <= self._width - indent - allowance:
            return text
        if self._depth is not None and level >= self._depth:
            return text
        if kind is dict and value:
            return self._dict(value, indent, allowance, level + 1)
        if kind in (list, tuple, set, frozenset) and value:
            start, end = {list: '[]', tuple: '()', set: '{}'}.get(kind, ('frozenset({', '})'))
            items = value
            if kind in (set, frozenset):
                try:
                    items = sorted(value)
                except TypeError:
                    items = sorted(value, key=repr)
                if kind is frozenset:
                    indent += 10
            if kind is tuple and len(value) == 1:
                end = ',)'
            return start + ' ' * (self._indent - 1) + self._items(items, indent, allowance + len(end), level + 1) + end
        if kind is str and len(value.split()) > 1:
            return self._text(value, indent, allowance, level)
        fields = getattr(kind, '__dataclass_fields__', None)
        if fields is not None and '__repr__' in kind.__dict__:
            name = kind.__name__
            inside = indent + len(name) + 1
            parts = []
            shown = [one for one in fields.values() if one.repr]
            for place, one in enumerate(shown):
                after = allowance + 1 if place == len(shown) - 1 else 1
                parts.append(f'{one.name}=' + self._show(getattr(value, one.name), inside + len(one.name) + 1, after, level + 1))
            return f'{name}(' + (',\n' + ' ' * inside).join(parts) + ')'
        return text

    def _dict(self, value, indent, allowance, level):
        pairs = self._pairs(value)
        parts = []
        inside = indent + self._indent
        for place, (key, one) in enumerate(pairs):
            name = self._line(key, level)
            after = allowance + 1 if place == len(pairs) - 1 else 1
            parts.append(f'{name}: ' + self._show(one, inside + len(name) + 2, after, level))
        return '{' + ' ' * (self._indent - 1) + (',\n' + ' ' * inside).join(parts) + '}'

    def _items(self, items, indent, allowance, level):
        items = list(items)
        inside = indent + self._indent
        between = ',\n' + ' ' * inside
        if not self._compact:
            return between.join([self._show(one, inside, allowance if place == len(items) - 1 else 1, level)
                                 for place, one in enumerate(items)])
        lines, now = [], ''
        width = self._width - inside + 1
        for place, one in enumerate(items):
            text = self._line(one, level)
            is_last = place == len(items) - 1
            room = width - (allowance if is_last else 1)
            if now and len(now) + 2 + len(text) < room:
                now += ', ' + text
                continue
            if now:
                lines.append(now)
            now = text if len(text) < room else self._show(one, inside, allowance if is_last else 1, level)
        lines.append(now)
        return between.join(lines)

    def _text(self, value, indent, allowance, level):
        import re
        in_brackets = level > 0
        width = self._width - indent - (0 if in_brackets else 1)
        allowance += not in_brackets
        chunks = []
        lines = value.splitlines(True)
        for place, line in enumerate(lines):
            is_last = place == len(lines) - 1
            room = width
            if len(repr(line)) <= room - (allowance if is_last else 0):
                chunks.append(repr(line))
                continue
            now = ''
            parts = re.findall(r'\S*\s*', line)
            parts.pop()
            for at, part in enumerate(parts):
                if at == len(parts) - 1 and is_last:
                    room -= allowance
                if len(repr(now + part)) > room:
                    if now:
                        chunks.append(repr(now))
                    now = part
                else:
                    now += part
            if now:
                chunks.append(repr(now))
        if len(chunks) == 1:
            return chunks[0]
        if in_brackets:
            return ('\n' + ' ' * indent).join(chunks)
        return '(' + ('\n' + ' ' * (indent + 1)).join(chunks) + ')'


def pprint(object, stream=None, indent=1, width=80, depth=None, *, compact=False, sort_dicts=True,
           underscore_numbers=False):
    PrettyPrinter(indent, width, depth, stream, compact=compact, sort_dicts=sort_dicts,
                  underscore_numbers=underscore_numbers).pprint(object)


def pformat(object, indent=1, width=80, depth=None, *, compact=False, sort_dicts=True,
            underscore_numbers=False):
    return PrettyPrinter(indent, width, depth, compact=compact, sort_dicts=sort_dicts,
                         underscore_numbers=underscore_numbers).pformat(object)


def pp(object, *args, sort_dicts=False, **named):
    pprint(object, *args, sort_dicts=sort_dicts, **named)


def saferepr(object):
    return PrettyPrinter()._line(object, 0)

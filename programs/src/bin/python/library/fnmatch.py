"""Names with `*` and `?` in them."""

import re as _re


def translate(pat):
    result = ''
    at = 0
    while at < len(pat):
        letter = pat[at]
        at += 1
        if letter == '*':
            result += '.*' if not result.endswith('.*') else ''
        elif letter == '?':
            result += '.'
        elif letter == '[' and (end := pat.find(']', at + 1 + pat.startswith('!', at))) > 0:
            inside = pat[at:end].replace('\\', '\\\\')
            if inside.startswith('!'):
                inside = '^' + inside[1:]
            result += f'[{inside}]'
            at = end + 1
        else:
            result += _re.escape(letter)
    return f'(?s:{result})\\z'


def fnmatchcase(name, pat):
    return _re.match(translate(pat), name) is not None


def fnmatch(name, pat):
    return fnmatchcase(name, pat)


def filter(names, pat):
    matches = _re.compile(translate(pat)).match
    return [name for name in names if matches(name)]

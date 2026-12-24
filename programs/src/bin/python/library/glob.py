"""Finds files whose names follow a pattern."""

import fnmatch as _fnmatch
import os as _os


def has_magic(s):
    return any(letter in s for letter in '*?[')


def escape(pathname):
    return ''.join([f'[{letter}]' if letter in '*?[' else letter for letter in pathname])


def _names(folder):
    try:
        return _os.listdir(folder or '.')
    except OSError:
        return []


def _find(folder, parts, recursive):
    if not parts:
        yield folder
        return
    part, rest = parts[0], parts[1:]
    if part == '**' and recursive:
        yield from _find(folder, rest, recursive) if rest else [folder + '/' if folder else folder]
        for name in _names(folder):
            path = _os.path.join(folder, name)
            if name.startswith('.'):
                continue
            if _os.path.isdir(path):
                if not rest:
                    yield path
                    yield from (one for one in _find(path, parts, recursive) if one != path + '/')
                else:
                    yield from _find(path, parts, recursive)
            elif not rest:
                yield path
        return
    if not has_magic(part):
        path = _os.path.join(folder, part)
        if _os.path.exists(path):
            yield from _find(path, rest, recursive)
        return
    for name in _fnmatch.filter(_names(folder), part):
        if name.startswith('.') and not part.startswith('.'):
            continue
        path = _os.path.join(folder, name)
        if not rest or _os.path.isdir(path):
            yield from _find(path, rest, recursive)


def iglob(pathname, *, root_dir=None, recursive=False, include_hidden=False):
    start = '/' if pathname.startswith('/') else ''
    parts = [part for part in pathname.split('/') if part]
    if root_dir is not None and not start:
        for one in _find(root_dir, parts, recursive):
            yield _os.path.relpath(one, root_dir)
        return
    for one in _find(start, parts, recursive):
        if one:
            yield one


def glob(pathname, **named):
    return list(iglob(pathname, **named))

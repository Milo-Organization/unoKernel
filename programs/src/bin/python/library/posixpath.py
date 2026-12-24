"""Paths of files, as texts."""

import _os

sep = '/'
altsep = None
curdir = '.'
pardir = '..'
extsep = '.'
pathsep = ':'
supports_unicode_filenames = True


def _text(path):
    return path if isinstance(path, str) else path.decode() if isinstance(path, bytes) else path.__fspath__()


def join(a, /, *paths):
    path = _text(a)
    for one in paths:
        one = _text(one)
        if one.startswith('/'):
            path = one
        elif not path or path.endswith('/'):
            path += one
        else:
            path += '/' + one
    return path


def split(p):
    p = _text(p)
    place = p.rfind('/') + 1
    head, tail = p[:place], p[place:]
    if head.strip('/'):
        head = head.rstrip('/')
    return head, tail


def basename(p):
    return split(p)[1]


def dirname(p):
    return split(p)[0]


def splitext(p):
    p = _text(p)
    start = p.rfind('/') + 1
    dot = p.rfind('.')
    if dot > start and p[start:dot].strip('.'):
        return p[:dot], p[dot:]
    return p, ''


def splitdrive(p):
    return '', _text(p)


def isabs(s):
    return _text(s).startswith('/')


def normpath(path):
    path = _text(path)
    if not path:
        return '.'
    parts = []
    for part in path.split('/'):
        if part in ('', '.'):
            continue
        if part != '..' or not path.startswith('/') and (not parts or parts[-1] == '..'):
            parts.append(part)
        elif parts:
            parts.pop()
    return ('/' if path.startswith('/') else '') + '/'.join(parts) or '.'


def abspath(path):
    return normpath(join(_os.getcwd(), path))


def realpath(path, *, strict=False):
    return abspath(path)


def normcase(s):
    return _text(s)


def _about(path):
    try:
        return _os.describe(path)
    except (OSError, ValueError):
        return None


def exists(path):
    return _about(path) is not None


lexists = exists


def isfile(path):
    about = _about(path)
    return about is not None and not about[0]


def isdir(s):
    about = _about(s)
    return about is not None and about[0]


def islink(path):
    return False


def ismount(path):
    return abspath(path) == '/'


def getsize(filename):
    return _os.describe(filename)[1]


def getmtime(filename):
    return float(_os.describe(filename)[2])


getctime = getatime = getmtime


def samefile(a, b):
    return abspath(a) == abspath(b)


def expanduser(path):
    path = _text(path)
    if path == '~' or path.startswith('~/'):
        return _os.home() + path[1:]
    return path


def expandvars(path):
    import os
    from string import Template
    return Template(_text(path)).safe_substitute(os.environ)


def commonprefix(m):
    m = [_text(one) for one in m]
    if not m:
        return ''
    first, last = min(m), max(m)
    for place, letter in enumerate(first):
        if letter != last[place]:
            return first[:place]
    return first


def commonpath(paths):
    paths = [_text(one) for one in paths]
    if not paths:
        raise ValueError('commonpath() arg is an empty sequence')
    is_whole = paths[0].startswith('/')
    if any(one.startswith('/') != is_whole for one in paths):
        raise ValueError("Can't mix absolute and relative paths")
    common = []
    for parts in zip(*[[part for part in one.split('/') if part and part != '.'] for one in paths]):
        if len(set(parts)) > 1:
            break
        common.append(parts[0])
    return ('/' if is_whole else '') + '/'.join(common)


def relpath(path, start='.'):
    if not path:
        raise ValueError('no path specified')
    own = [part for part in abspath(path).split('/') if part]
    start = [part for part in abspath(start).split('/') if part]
    same = 0
    while same < min(len(own), len(start)) and own[same] == start[same]:
        same += 1
    return '/'.join(['..'] * (len(start) - same) + own[same:]) or '.'

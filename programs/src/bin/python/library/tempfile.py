"""Files that are only there for a while."""

import os as _os
import random as _random


def gettempdir():
    folder = _os.path.join(_os.environ['HOME'], '.temporary')
    _os.makedirs(folder, exist_ok=True)
    return folder


def _name(suffix, prefix, dir):
    letters = ''.join(_random.choices('abcdefghijklmnopqrstuvwxyz0123456789_', k=8))
    return _os.path.join(dir or gettempdir(), f"{prefix or 'tmp'}{letters}{suffix or ''}")


def mkdtemp(suffix=None, prefix=None, dir=None):
    path = _name(suffix, prefix, dir)
    _os.mkdir(path)
    return path


class TemporaryDirectory:
    def __init__(self, suffix=None, prefix=None, dir=None, ignore_cleanup_errors=False, *, delete=True):
        self.name = mkdtemp(suffix, prefix, dir)
        self._deletes = delete

    def cleanup(self):
        import shutil
        shutil.rmtree(self.name, ignore_errors=True)

    def __enter__(self):
        return self.name

    def __exit__(self, *error):
        if self._deletes:
            self.cleanup()


class NamedTemporaryFile:
    def __init__(self, mode='w+b', buffering=-1, encoding=None, newline=None, suffix=None, prefix=None,
                 dir=None, delete=True, **named):
        self.name = _name(suffix, prefix, dir)
        self.file = open(self.name, mode)
        self._deletes = delete

    def __getattr__(self, name):
        return getattr(self.file, name)

    def __enter__(self):
        return self

    def __exit__(self, *error):
        self.close()

    def __iter__(self):
        return iter(self.file)

    def close(self):
        self.file.close()
        if self._deletes and _os.path.exists(self.name):
            _os.remove(self.name)


TemporaryFile = NamedTemporaryFile


def mkstemp(suffix=None, prefix=None, dir=None, text=False):
    path = _name(suffix, prefix, dir)
    open(path, 'w').close()
    return 0, path

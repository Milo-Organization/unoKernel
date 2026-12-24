"""Paths of files, as objects."""

import fnmatch as _fnmatch
import os as _os


class PurePosixPath:
    def __init__(self, *args):
        text = _os.path.join(*args) if args else ''
        parts = [part for part in text.split('/') if part and part != '.']
        self._root = '/' if text.startswith('/') else ''
        self._parts = parts
        self._text = self._root + '/'.join(parts) or '.'

    def _new(self, root, parts):
        return type(self)(root + '/'.join(parts))

    def __fspath__(self):
        return self._text

    def __str__(self):
        return self._text

    as_posix = __str__

    def __repr__(self):
        return f'{type(self).__name__}({self._text!r})'

    def __eq__(self, other):
        return isinstance(other, PurePosixPath) and self._text == other._text

    def __hash__(self):
        return hash(self._text)

    def __lt__(self, other):
        return (self._root, self._parts) < (other._root, other._parts)

    def __le__(self, other):
        return not other < self

    def __gt__(self, other):
        return other < self

    def __ge__(self, other):
        return not self < other

    def __truediv__(self, other):
        if not isinstance(other, (str, PurePosixPath)):
            return NotImplemented
        return type(self)(self, other)

    def __rtruediv__(self, other):
        return type(self)(other, self)

    def joinpath(self, *others):
        return type(self)(self, *others)

    root = anchor = property(lambda self: self._root)
    drive = ''

    @property
    def parts(self):
        return tuple(([self._root] if self._root else []) + self._parts)

    @property
    def name(self):
        return self._parts[-1] if self._parts else ''

    @property
    def suffix(self):
        return _os.path.splitext(self.name)[1]

    @property
    def suffixes(self):
        name = self.name.lstrip('.')
        return ['.' + part for part in name.split('.')[1:]]

    @property
    def stem(self):
        return _os.path.splitext(self.name)[0]

    @property
    def parent(self):
        return self._new(self._root, self._parts[:-1])

    @property
    def parents(self):
        count = len(self._parts)
        return tuple([self._new(self._root, self._parts[:place]) for place in reversed(range(count))])

    def is_absolute(self):
        return bool(self._root)

    def with_name(self, name):
        if not self.name:
            raise ValueError(f'{self!r} has an empty name')
        return self._new(self._root, self._parts[:-1] + [name])

    def with_stem(self, stem):
        return self.with_name(stem + self.suffix)

    def with_suffix(self, suffix):
        if suffix and not suffix.startswith('.'):
            raise ValueError(f'Invalid suffix {suffix!r}')
        return self.with_name(self.stem + suffix)

    def is_relative_to(self, other):
        other = type(self)(other)
        return self._root == other._root and self._parts[:len(other._parts)] == other._parts

    def relative_to(self, other, *, walk_up=False):
        other = type(self)(other)
        if self.is_relative_to(other):
            return self._new('', self._parts[len(other._parts):])
        if walk_up:
            return type(self)(_os.path.relpath(self, other))
        raise ValueError(f'{str(self)!r} is not in the subpath of {str(other)!r}')

    def match(self, path_pattern, *, case_sensitive=None):
        wanted = type(self)(path_pattern)
        if wanted._root:
            pairs = zip(self._parts, wanted._parts)
            fits = self._root and len(self._parts) == len(wanted._parts)
        else:
            pairs = zip(reversed(self._parts), reversed(wanted._parts))
            fits = len(self._parts) >= len(wanted._parts)
        return bool(fits) and all(_fnmatch.fnmatchcase(own, one) for own, one in pairs)


PurePath = PurePosixPath


class PosixPath(PurePosixPath):
    @classmethod
    def cwd(cls):
        return cls(_os.getcwd())

    @classmethod
    def home(cls):
        return cls(_os.path.expanduser('~'))

    def exists(self):
        return _os.path.exists(self)

    def is_file(self):
        return _os.path.isfile(self)

    def is_dir(self):
        return _os.path.isdir(self)

    def is_symlink(self):
        return False

    def stat(self):
        return _os.stat(self)

    def absolute(self):
        return type(self)(_os.getcwd(), self)

    def resolve(self, strict=False):
        if strict and not self.exists():
            raise FileNotFoundError(2, 'No such file or directory', str(self))
        return type(self)(_os.path.abspath(self))

    def expanduser(self):
        return type(self)(_os.path.expanduser(self))

    def samefile(self, other_path):
        return _os.path.samefile(self, other_path)

    def open(self, mode='r', buffering=-1, encoding=None, errors=None, newline=None):
        return open(self, mode)

    def read_text(self, encoding=None, errors=None, newline=None):
        with open(self) as file:
            return file.read()

    def read_bytes(self):
        with open(self, 'rb') as file:
            return file.read()

    def write_text(self, data, encoding=None, errors=None, newline=None):
        if not isinstance(data, str):
            raise TypeError(f'data must be str, not {type(data).__name__}')
        with open(self, 'w') as file:
            return file.write(data)

    def write_bytes(self, data):
        with open(self, 'wb') as file:
            return file.write(data)

    def touch(self, mode=0o666, exist_ok=True):
        if self.exists():
            if not exist_ok:
                raise FileExistsError(17, 'File exists', str(self))
        else:
            open(self, 'w').close()

    def mkdir(self, mode=0o777, parents=False, exist_ok=False):
        if parents and not self.parent.exists():
            self.parent.mkdir(parents=True, exist_ok=True)
        try:
            _os.mkdir(self)
        except FileExistsError:
            if not exist_ok or not self.is_dir():
                raise

    def rmdir(self):
        _os.rmdir(self)

    def unlink(self, missing_ok=False):
        try:
            _os.remove(self)
        except FileNotFoundError:
            if not missing_ok:
                raise

    def rename(self, target):
        _os.rename(self, target)
        return type(self)(target)

    replace = rename

    def iterdir(self):
        for name in _os.listdir(self):
            yield self / name

    def glob(self, pattern, *, case_sensitive=None):
        import glob
        for one in glob.iglob(_os.path.join(self, pattern), recursive=True):
            yield type(self)(one)

    def rglob(self, pattern, *, case_sensitive=None):
        return self.glob('**/' + str(pattern))

    def walk(self, top_down=True, on_error=None, follow_symlinks=False):
        for folder, folders, files in _os.walk(self, top_down, on_error):
            yield type(self)(folder), folders, files


Path = PosixPath

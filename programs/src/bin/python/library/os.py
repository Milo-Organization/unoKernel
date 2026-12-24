"""Files, folders and what else the kernel knows."""

import _os
import sys as _sys
import posixpath as path

_sys.modules['os.path'] = path
name = 'uno'
sep = '/'
altsep = None
extsep = '.'
pathsep = ':'
linesep = '\n'
curdir = '.'
pardir = '..'
devnull = '/dev/null'
error = OSError
F_OK, X_OK, W_OK, R_OK = 0, 1, 2, 4

environ = {'HOME': _os.home(), 'USER': _os.user() or '', 'COMPUTERNAME': _os.device()}
getcwd = _os.getcwd
chdir = _os.chdir
rmdir = _os.rmdir
remove = unlink = _os.remove


def getenv(key, default=None):
    return environ.get(key, default)


def putenv(key, value):
    environ[key] = value


def fspath(path):
    if isinstance(path, (str, bytes)):
        return path
    if hasattr(path, '__fspath__'):
        return path.__fspath__()
    raise TypeError(f'expected str, bytes or os.PathLike object, not {type(path).__name__}')


fsencode = lambda path: fspath(path).encode()
fsdecode = lambda path: path.decode() if isinstance(path, bytes) else fspath(path)


class PathLike:
    pass


class stat_result:
    def __init__(self, about):
        is_folder, self.st_size, changed = about
        self.st_mode = 0o040755 if is_folder else 0o100644
        self.st_mtime = self.st_ctime = self.st_atime = float(changed)
        self.st_mtime_ns = changed * 1000000000
        self.st_ino = self.st_dev = self.st_uid = self.st_gid = 0
        self.st_nlink = 1

    def __getitem__(self, place):
        return (self.st_mode, 0, 0, 1, 0, 0, self.st_size, int(self.st_atime), int(self.st_mtime),
                int(self.st_ctime))[place]

    def __repr__(self):
        return f'os.stat_result(st_mode={self.st_mode}, st_size={self.st_size}, st_mtime={self.st_mtime})'


def stat(path, *, dir_fd=None, follow_symlinks=True):
    return stat_result(_os.describe(path))


lstat = stat


def access(path, mode):
    return _sys.modules['os.path'].exists(path)


def mkdir(path, mode=0o777):
    _os.mkdir(path)


def makedirs(name, mode=0o777, exist_ok=False):
    name = fspath(name)
    above = path.dirname(name.rstrip('/'))
    if above and not path.isdir(above):
        makedirs(above, exist_ok=True)
    try:
        _os.mkdir(name)
    except FileExistsError:
        if not exist_ok or not path.isdir(name):
            raise


def removedirs(name):
    rmdir(name)
    above = path.dirname(fspath(name).rstrip('/'))
    while above and above != '/':
        try:
            rmdir(above)
        except OSError:
            break
        above = path.dirname(above)


def rename(src, dst):
    if path.isfile(dst):
        remove(dst)
    _os.rename(src, dst)


replace = rename


def listdir(path='.'):
    return [one for one, _ in _os.list(path or '.')]


class DirEntry:
    def __init__(self, folder, name, about):
        self.name = name
        self.path = path.join(folder, name)
        self._about = about

    def is_dir(self, *, follow_symlinks=True):
        return self._about[0]

    def is_file(self, *, follow_symlinks=True):
        return not self._about[0]

    def is_symlink(self):
        return False

    def stat(self, *, follow_symlinks=True):
        return stat_result(self._about)

    def __fspath__(self):
        return self.path

    def __repr__(self):
        return f'<DirEntry {self.name!r}>'


class scandir:
    def __init__(self, path='.'):
        path = fspath(path)
        self._all = iter([DirEntry(path, name, about) for name, about in _os.list(path)])

    def __iter__(self):
        return self._all

    def __next__(self):
        return next(self._all)

    def __enter__(self):
        return self

    def __exit__(self, *error):
        pass

    def close(self):
        pass


def walk(top, topdown=True, onerror=None, followlinks=False):
    top = fspath(top)
    try:
        all = _os.list(top)
    except OSError as error:
        if onerror is not None:
            onerror(error)
        return
    folders = [name for name, about in all if about[0]]
    files = [name for name, about in all if not about[0]]
    if topdown:
        yield top, folders, files
    for name in folders:
        yield from walk(path.join(top, name), topdown, onerror)
    if not topdown:
        yield top, folders, files


def system(command):
    """Runs a program. The rest of the line is for the program."""
    name, _, argument = command.strip().partition(' ')
    if name in ('clear', 'cls'):
        _os.clear()
        return 0
    try:
        return _os.run(name, argument.strip())
    except OSError:
        print(f'there is no program "{name}"')
        return 127


def startfile(path):
    return system(path)


def get_terminal_size(fd=1):
    return terminal_size((80, 24))


class terminal_size(tuple):
    columns = property(lambda self: self[0])
    lines = property(lambda self: self[1])

    def __repr__(self):
        return f'os.terminal_size(columns={self[0]}, lines={self[1]})'


def cpu_count():
    return _os.processors()


process_cpu_count = cpu_count


def getlogin():
    return _os.user()


def getpid():
    return 1


def urandom(size):
    import _random
    return _random.secret(size)


class uname_result(tuple):
    sysname = property(lambda self: self[0])
    nodename = property(lambda self: self[1])
    release = property(lambda self: self[2])
    version = property(lambda self: self[3])
    machine = property(lambda self: self[4])


def uname():
    return uname_result(('unoKernel', _os.device(), '', '', 'x86_64'))


def _exit(status):
    _sys.exit(status)

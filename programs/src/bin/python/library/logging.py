"""Notes about what a program does."""

import sys as _sys
import time as _time

CRITICAL = FATAL = 50
ERROR = 40
WARNING = WARN = 30
INFO = 20
DEBUG = 10
NOTSET = 0
_NAMES = {50: 'CRITICAL', 40: 'ERROR', 30: 'WARNING', 20: 'INFO', 10: 'DEBUG', 0: 'NOTSET'}
BASIC_FORMAT = '%(levelname)s:%(name)s:%(message)s'


def getLevelName(level):
    if isinstance(level, str):
        return next((number for number, name in _NAMES.items() if name == level), f'Level {level}')
    return _NAMES.get(level, f'Level {level}')


def addLevelName(level, levelName):
    _NAMES[level] = levelName


def _level(level):
    if isinstance(level, str):
        number = getLevelName(level)
        if not isinstance(number, int):
            raise ValueError(f'Unknown level: {level!r}')
        return number
    return level


class LogRecord:
    def __init__(self, name, level, message, args, error, more):
        self.name, self.levelno, self.levelname = name, level, getLevelName(level)
        self.msg, self.args, self.exc_info = message, args, error
        self.created = _time.time()
        self.msecs = self.created % 1 * 1000
        self.relativeCreated = (_time.monotonic() - _start) * 1000
        self.module = self.filename = self.funcName = self.pathname = ''
        self.lineno = 0
        self.process, self.thread = 1, 1
        self.threadName, self.processName = 'MainThread', 'MainProcess'
        self.__dict__.update(more or {})

    def getMessage(self):
        text = str(self.msg)
        if self.args:
            args = self.args
            if len(args) == 1 and isinstance(args[0], dict) and args[0]:
                args = args[0]
            text = text % args
        return text


_start = _time.monotonic()


class Formatter:
    def __init__(self, fmt=None, datefmt=None, style='%', validate=True, *, defaults=None):
        self._format = fmt or {'%': '%(message)s', '{': '{message}', '$': '${message}'}[style]
        self._style, self.datefmt = style, datefmt

    def formatTime(self, record, datefmt=None):
        t = _time.localtime(record.created)
        if datefmt:
            return _time.strftime(datefmt, t)
        return _time.strftime('%Y-%m-%d %H:%M:%S', t) + f',{int(record.msecs):03}'

    def formatException(self, error):
        import traceback
        return ''.join(traceback.format_exception(*error)).rstrip('\n')

    def format(self, record):
        record.message = record.getMessage()
        record.asctime = self.formatTime(record, self.datefmt)
        names = record.__dict__
        if self._style == '%':
            text = self._format % names
        elif self._style == '{':
            text = self._format.format(**names)
        else:
            from string import Template
            text = Template(self._format).substitute(names)
        if record.exc_info:
            text += '\n' + self.formatException(record.exc_info)
        return text


class _Filtered:
    def addFilter(self, filter): self.filters.append(filter)
    def removeFilter(self, filter): self.filters.remove(filter)

    def filter(self, record):
        return all(one.filter(record) if hasattr(one, 'filter') else one(record) for one in self.filters)


class Filter:
    def __init__(self, name=''):
        self.name = name

    def filter(self, record):
        return not self.name or record.name == self.name or record.name.startswith(self.name + '.')


class Handler(_Filtered):
    def __init__(self, level=NOTSET):
        self.level = _level(level)
        self.formatter = None
        self.filters = []

    def setLevel(self, level): self.level = _level(level)
    def setFormatter(self, fmt): self.formatter = fmt
    def format(self, record): return (self.formatter or Formatter()).format(record)
    def emit(self, record): raise NotImplementedError('emit must be implemented by Handler subclasses')
    def flush(self): pass
    def close(self): pass

    def handle(self, record):
        if self.filter(record):
            self.emit(record)


class StreamHandler(Handler):
    terminator = '\n'

    def __init__(self, stream=None):
        super().__init__()
        self.stream = stream or _sys.stderr

    def emit(self, record):
        self.stream.write(self.format(record) + self.terminator)


class FileHandler(StreamHandler):
    def __init__(self, filename, mode='a', encoding=None, delay=False, errors=None):
        super().__init__(open(filename, mode))
        self.baseFilename = filename

    def emit(self, record):
        super().emit(record)
        self.stream.flush()

    def close(self):
        self.stream.close()


class NullHandler(Handler):
    def handle(self, record): pass


class Logger(_Filtered):
    def __init__(self, name, level=NOTSET):
        self.name, self.level = name, _level(level)
        self.parent = None
        self.propagate = True
        self.disabled = False
        self.handlers = []
        self.filters = []

    def setLevel(self, level): self.level = _level(level)

    def addHandler(self, hdlr):
        if hdlr not in self.handlers:
            self.handlers.append(hdlr)

    def removeHandler(self, hdlr):
        if hdlr in self.handlers:
            self.handlers.remove(hdlr)

    def getEffectiveLevel(self):
        one = self
        while one:
            if one.level:
                return one.level
            one = one.parent
        return NOTSET

    def isEnabledFor(self, level):
        return not self.disabled and level > _disabled and level >= self.getEffectiveLevel()

    def hasHandlers(self):
        one = self
        while one:
            if one.handlers:
                return True
            one = one.parent if one.propagate else None
        return False

    def getChild(self, suffix):
        return getLogger(suffix if self is root else f'{self.name}.{suffix}')

    def log(self, level, msg, *args, exc_info=None, extra=None, stack_info=False, stacklevel=1):
        if not self.isEnabledFor(level):
            return
        if isinstance(exc_info, BaseException):
            exc_info = type(exc_info), exc_info, exc_info.__traceback__
        elif exc_info:
            exc_info = _sys.exc_info()
        self.handle(LogRecord(self.name, level, msg, args, exc_info, extra))

    def handle(self, record):
        if not self.filter(record):
            return
        one, is_shown = self, False
        while one:
            for handler in one.handlers:
                is_shown = True
                if record.levelno >= handler.level:
                    handler.handle(record)
            one = one.parent if one.propagate else None
        if not is_shown and record.levelno >= WARNING:
            _sys.stderr.write(record.getMessage() + '\n')

    def debug(self, msg, *args, **named): self.log(DEBUG, msg, *args, **named)
    def info(self, msg, *args, **named): self.log(INFO, msg, *args, **named)
    def warning(self, msg, *args, **named): self.log(WARNING, msg, *args, **named)
    def error(self, msg, *args, **named): self.log(ERROR, msg, *args, **named)
    def critical(self, msg, *args, **named): self.log(CRITICAL, msg, *args, **named)
    def exception(self, msg, *args, exc_info=True, **named): self.log(ERROR, msg, *args, exc_info=exc_info, **named)
    fatal = critical

    def __repr__(self):
        return f'<Logger {self.name} ({getLevelName(self.getEffectiveLevel())})>'


class _Root(Logger):
    def __repr__(self):
        return f'<RootLogger root ({getLevelName(self.level)})>'


root = _Root('root', WARNING)
_all = {}
_disabled = NOTSET


def getLogger(name=None):
    if not name or name == 'root':
        return root
    if name not in _all:
        one = _all[name] = Logger(name)
        above = name.rpartition('.')[0]
        one.parent = getLogger(above) if above else root
    return _all[name]


def disable(level=CRITICAL):
    global _disabled
    _disabled = _level(level)


def basicConfig(*, filename=None, filemode='a', format=None, datefmt=None, style='%', level=None,
                stream=None, handlers=None, force=False, encoding=None, errors=None):
    if force:
        root.handlers.clear()
    if root.handlers:
        return
    if handlers is None:
        handlers = [FileHandler(filename, filemode) if filename else StreamHandler(stream)]
    format = format or {'%': BASIC_FORMAT, '{': '{levelname}:{name}:{message}',
                        '$': '${levelname}:${name}:${message}'}[style]
    for one in handlers:
        if one.formatter is None:
            one.setFormatter(Formatter(format, datefmt, style))
        root.addHandler(one)
    if level is not None:
        root.setLevel(level)


def _on_root(name):
    def action(msg, *args, **named):
        if not root.handlers:
            basicConfig()
        getattr(root, name)(msg, *args, **named)
    return action


debug, info, warning, error, critical, exception, log = [
    _on_root(_name) for _name in ('debug', 'info', 'warning', 'error', 'critical', 'exception', 'log')]
fatal = critical


def shutdown():
    for one in [root, *_all.values()]:
        for handler in one.handlers:
            handler.flush()


def captureWarnings(capture):
    pass

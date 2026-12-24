"""Tells about things that are not good, but no error."""

import sys as _sys

_action = 'default'
_seen = set()
filters = []


def _set(action):
    global _action
    _action = action


def simplefilter(action, category=Warning, lineno=0, append=False):
    _set(action)


def filterwarnings(action, message='', category=Warning, module='', lineno=0, append=False):
    _set(action)


def resetwarnings():
    _set('default')


def formatwarning(message, category, filename, lineno, line=None):
    return f'{category.__name__}: {message}\n'


def showwarning(message, category, filename, lineno, file=None, line=None):
    (file or _sys.stderr).write(formatwarning(message, category, filename, lineno, line))


def warn(message, category=None, stacklevel=1, source=None):
    if isinstance(message, Warning):
        category = type(message)
    category = category or UserWarning
    if _action == 'ignore':
        return
    if _action == 'error':
        raise message if isinstance(message, Warning) else category(message)
    key = category, str(message)
    if _action not in ('always', 'all') and _caught is None:
        if key in _seen or issubclass(category, (DeprecationWarning, PendingDeprecationWarning, ImportWarning)):
            return
        _seen.add(key)
    if _caught is not None:
        _caught.append(WarningMessage(message if isinstance(message, Warning) else category(message), category))
    else:
        showwarning(message, category, '', 0)


class WarningMessage:
    def __init__(self, message, category):
        self.message, self.category = message, category
        self.filename, self.lineno = '', 0


_caught = None


class catch_warnings:
    def __init__(self, *, record=False, action=None, category=Warning):
        self._record = record
        self._new = action

    def __enter__(self):
        global _caught
        self._old = _action, _caught
        if self._new:
            _set(self._new)
        if self._record:
            _caught = []
            return _caught

    def __exit__(self, *error):
        global _caught
        action, _caught = self._old
        _set(action)


def deprecated(message, /, *, category=DeprecationWarning, stacklevel=1):
    def change(one):
        one.__deprecated__ = message
        return one
    return change

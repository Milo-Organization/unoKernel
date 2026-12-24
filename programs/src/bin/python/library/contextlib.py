"""Things for `with`."""

import sys as _sys
from functools import wraps as _wraps


class AbstractContextManager:
    def __enter__(self):
        return self

    def __exit__(self, kind, error, traceback):
        return None


class ContextDecorator:
    def _recreate_cm(self):
        return self

    def __call__(self, function):
        @_wraps(function)
        def inside(*arguments, **named):
            with self._recreate_cm():
                return function(*arguments, **named)
        return inside


class _GeneratorContextManager(ContextDecorator):
    def __init__(self, function, arguments, named):
        self._start = function, arguments, named
        self.gen = function(*arguments, **named)

    def _recreate_cm(self):
        return type(self)(*self._start)

    def __enter__(self):
        try:
            return next(self.gen)
        except StopIteration:
            raise RuntimeError("generator didn't yield") from None

    def __exit__(self, kind, error, traceback):
        if error is None:
            try:
                next(self.gen)
            except StopIteration:
                return False
            raise RuntimeError("generator didn't stop")
        try:
            self.gen.throw(error)
        except StopIteration as stop:
            return stop is not error
        except BaseException as other:
            if other is error:
                return False
            if isinstance(error, StopIteration) and other.__cause__ is error:
                return False
            raise
        raise RuntimeError("generator didn't stop after throw()")


def contextmanager(function):
    @_wraps(function)
    def helper(*arguments, **named):
        return _GeneratorContextManager(function, arguments, named)
    return helper


class suppress:
    def __init__(self, *exceptions):
        self._exceptions = exceptions

    def __enter__(self):
        pass

    def __exit__(self, kind, error, traceback):
        return error is not None and isinstance(error, self._exceptions)


class closing:
    def __init__(self, thing):
        self.thing = thing

    def __enter__(self):
        return self.thing

    def __exit__(self, *error):
        self.thing.close()


class nullcontext:
    def __init__(self, enter_result=None):
        self.enter_result = enter_result

    def __enter__(self):
        return self.enter_result

    def __exit__(self, *error):
        pass


class _Redirect:
    _name = 'stdout'

    def __init__(self, new_target):
        self._new = new_target
        self._old = []

    def __enter__(self):
        self._old.append(getattr(_sys, self._name))
        setattr(_sys, self._name, self._new)
        return self._new

    def __exit__(self, *error):
        setattr(_sys, self._name, self._old.pop())


class redirect_stdout(_Redirect):
    pass


class redirect_stderr(_Redirect):
    _name = 'stderr'

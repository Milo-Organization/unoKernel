"""Runs functions when the program ends."""

_all = []


def register(func, /, *args, **kwargs):
    _all.append((func, args, kwargs))
    return func


def unregister(func, /):
    _all[:] = [one for one in _all if one[0] != func]


def _run_exitfuncs():
    while _all:
        func, args, kwargs = _all.pop()
        try:
            func(*args, **kwargs)
        except Exception:
            import traceback
            traceback.print_exc()

"""Copies of things."""


class Error(Exception):
    pass


error = Error
_FIXED = (type(None), int, float, bool, str, bytes, type, range, type(...), type(NotImplemented),
          type(len), type(lambda: 0), property)


def _rebuild(x, state):
    cls = type(x)
    if isinstance(x, (list, dict, set, tuple, int, float, str, bytes)):
        for base in (list, dict, set, tuple, int, float, str, bytes):
            if isinstance(x, base):
                y = base.__new__(cls, x) if base not in (list, dict, set) else base.__new__(cls)
                if base is list:
                    list.extend(y, x)
                elif base is dict:
                    dict.update(y, x)
                elif base is set:
                    set.update(y, x)
                break
    else:
        y = object.__new__(cls)
    if hasattr(x, '__setstate__') and hasattr(x, '__getstate__'):
        y.__setstate__(state)
    else:
        for name, value in state.items():
            object.__setattr__(y, name, value)
    return y


def _state(x):
    if hasattr(x, '__setstate__') and hasattr(x, '__getstate__'):
        return x.__getstate__()
    return dict(getattr(x, '__dict__', {}))


def copy(x):
    cls = type(x)
    if cls in _FIXED or isinstance(x, _FIXED[7:]) or cls in (tuple, frozenset):
        return x
    if cls in (list, dict, set):
        return x.copy()
    own = getattr(cls, '__copy__', None)
    if own is not None:
        return own(x)
    if isinstance(x, BaseException):
        return cls(*x.args)
    return _rebuild(x, _state(x))


def deepcopy(x, memo=None):
    cls = type(x)
    if cls in _FIXED or isinstance(x, type):
        return x
    if memo is None:
        memo = {}
    known = memo.get(id(x))
    if known is not None:
        return known
    if cls is list:
        y = []
        memo[id(x)] = y
        for one in x:
            y.append(deepcopy(one, memo))
    elif cls is dict:
        y = {}
        memo[id(x)] = y
        for key, value in x.items():
            y[deepcopy(key, memo)] = deepcopy(value, memo)
    elif cls is tuple:
        y = [deepcopy(one, memo) for one in x]
        y = x if all(a is b for a, b in zip(x, y)) else tuple(y)
    elif cls in (set, frozenset):
        y = cls([deepcopy(one, memo) for one in x])
    elif getattr(cls, '__deepcopy__', None) is not None:
        y = x.__deepcopy__(memo)
    elif isinstance(x, BaseException):
        y = cls(*deepcopy(x.args, memo))
    else:
        y = _rebuild(x, {})
        memo[id(x)] = y
        if isinstance(x, list):
            y[:] = [deepcopy(one, memo) for one in list.__iter__(x)]
        elif isinstance(x, dict):
            dict.clear(y)
            for key, value in dict.items(x):
                dict.__setitem__(y, deepcopy(key, memo), deepcopy(value, memo))
        state = deepcopy(_state(x), memo)
        if hasattr(x, '__setstate__') and hasattr(x, '__getstate__'):
            y.__setstate__(state)
        else:
            for name, value in state.items():
                object.__setattr__(y, name, value)
    memo[id(x)] = y
    # As long as this is there, nothing else gets the same number.
    memo.setdefault('kept', []).append(x)
    return y


def replace(obj, /, **changes):
    own = getattr(type(obj), '__replace__', None)
    if own is None:
        from dataclasses import is_dataclass, replace
        if is_dataclass(obj):
            return replace(obj, **changes)
        raise TypeError(f'replace() does not support {type(obj).__name__} objects')
    return own(obj, **changes)

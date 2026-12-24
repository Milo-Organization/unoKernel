"""Functions that work with functions."""

from collections import namedtuple as _namedtuple

WRAPPER_ASSIGNMENTS = ('__module__', '__name__', '__qualname__', '__doc__')
WRAPPER_UPDATES = ('__dict__',)
_missing = object()


def update_wrapper(wrapper, wrapped, assigned=WRAPPER_ASSIGNMENTS, updated=WRAPPER_UPDATES):
    for name in assigned:
        value = getattr(wrapped, name, _missing)
        if value is not _missing:
            try:
                setattr(wrapper, name, value)
            except (AttributeError, TypeError):
                pass
    for name in updated:
        for key, value in getattr(wrapped, name, {}).items():
            setattr(wrapper, key, value)
    wrapper.__wrapped__ = wrapped
    return wrapper


def wraps(wrapped, assigned=WRAPPER_ASSIGNMENTS, updated=WRAPPER_UPDATES):
    return lambda wrapper: update_wrapper(wrapper, wrapped, assigned, updated)


def reduce(function, iterable, /, initial=_missing):
    iterator = iter(iterable)
    if initial is _missing:
        initial = next(iterator, _missing)
        if initial is _missing:
            raise TypeError('reduce() of empty iterable with no initial value')
    for one in iterator:
        initial = function(initial, one)
    return initial


class partial:
    def __init__(self, func, /, *args, **keywords):
        if not callable(func):
            raise TypeError('the first argument must be callable')
        if isinstance(func, partial):
            args = func.args + args
            keywords = {**func.keywords, **keywords}
            func = func.func
        self.func = func
        self.args = args
        self.keywords = keywords

    def __call__(self, /, *args, **keywords):
        return self.func(*self.args, *args, **{**self.keywords, **keywords})

    def __repr__(self):
        parts = [repr(self.func), *map(repr, self.args)]
        parts += [f'{name}={value!r}' for name, value in self.keywords.items()]
        return f"functools.partial({', '.join(parts)})"


class partialmethod:
    def __init__(self, func, /, *args, **keywords):
        self.func = func
        self.args = args
        self.keywords = keywords

    def __get__(self, instance, owner=None):
        function = self.func.__get__(instance, owner)
        return partial(function, *self.args, **self.keywords)


def cmp_to_key(mycmp):
    class Key:
        __slots__ = ('obj',)

        def __init__(self, obj):
            self.obj = obj

        def __lt__(self, other):
            return mycmp(self.obj, other.obj) < 0

        def __gt__(self, other):
            return mycmp(self.obj, other.obj) > 0

        def __eq__(self, other):
            return mycmp(self.obj, other.obj) == 0

        def __le__(self, other):
            return mycmp(self.obj, other.obj) <= 0

        def __ge__(self, other):
            return mycmp(self.obj, other.obj) >= 0
        __hash__ = None
    return Key


def total_ordering(cls):
    has = [name for name in ('__lt__', '__le__', '__gt__', '__ge__')
           if any(name in one.__dict__ for one in cls.__mro__[:-1])]
    if not has:
        raise ValueError('must define at least one ordering operation: < > <= >=')
    first = has[0]
    own = getattr(cls, first)

    def make(name, answer):
        def method(self, other):
            result = own(self, other)
            return result if result is NotImplemented else answer(result, self, other)
        method.__name__ = name
        return method
    # What the others are if the first one and `==` are known.
    others = {
        '__lt__': {'__gt__': lambda r, a, b: not r and a != b, '__le__': lambda r, a, b: r or a == b,
                   '__ge__': lambda r, a, b: not r},
        '__le__': {'__ge__': lambda r, a, b: not r or a == b, '__lt__': lambda r, a, b: r and a != b,
                   '__gt__': lambda r, a, b: not r},
        '__gt__': {'__lt__': lambda r, a, b: not r and a != b, '__ge__': lambda r, a, b: r or a == b,
                   '__le__': lambda r, a, b: not r},
        '__ge__': {'__le__': lambda r, a, b: not r or a == b, '__gt__': lambda r, a, b: r and a != b,
                   '__lt__': lambda r, a, b: not r},
    }[first]
    for name, answer in others.items():
        if name not in has:
            setattr(cls, name, make(name, answer))
    return cls


_CacheInfo = _namedtuple('CacheInfo', ['hits', 'misses', 'maxsize', 'currsize'])


def lru_cache(maxsize=128, typed=False):
    if callable(maxsize):
        return _cached(maxsize, 128, typed)
    return lambda function: _cached(function, maxsize, typed)


def cache(function, /):
    return _cached(function, None, False)


def _cached(function, maxsize, typed):
    results = {}
    hits = misses = 0

    def wrapper(*arguments, **named):
        nonlocal hits, misses
        key = arguments
        if named:
            key = (arguments, tuple(named.items()))
        if typed:
            key = (key, tuple([type(one) for one in arguments]))
        result = results.get(key, _missing)
        if result is not _missing:
            hits += 1
            if maxsize is not None:
                # The newest ones are at the end.
                del results[key]
                results[key] = result
            return result
        misses += 1
        result = function(*arguments, **named)
        if maxsize != 0:
            if maxsize is not None and len(results) >= maxsize:
                del results[next(iter(results))]
            results[key] = result
        return result

    def cache_info():
        return _CacheInfo(hits, misses, maxsize, len(results))

    def cache_clear():
        nonlocal hits, misses
        results.clear()
        hits = misses = 0

    wrapper.cache_info = cache_info
    wrapper.cache_clear = cache_clear
    wrapper.cache_parameters = lambda: {'maxsize': maxsize, 'typed': typed}
    return update_wrapper(wrapper, function)


class cached_property:
    def __init__(self, func):
        self.func = func
        self.attrname = None
        self.__doc__ = func.__doc__

    def __set_name__(self, owner, name):
        self.attrname = name

    def __get__(self, instance, owner=None):
        if instance is None:
            return self
        value = self.func(instance)
        instance.__dict__[self.attrname] = value
        return value


def singledispatch(function):
    known = {object: function}

    def dispatch(cls):
        for one in cls.__mro__:
            if one in known:
                return known[one]
        for one in known:
            if issubclass(cls, one):
                return known[one]

    def register(cls, func=None):
        if func is None:
            if isinstance(cls, type) or isinstance(cls, tuple):
                return lambda func: register(cls, func)
            func = cls
            kinds = list(getattr(func, '__annotations__', {}).values())
            if kinds and isinstance(kinds[0], type):
                return register(kinds[0], func)
            raise TypeError(f'Invalid first argument to `register()`: {func!r}. '
                            'Use the class as the argument.')
        for one in cls if isinstance(cls, tuple) else (cls,):
            known[one] = func
        return func

    def wrapper(*arguments, **named):
        if not arguments:
            raise TypeError(f'{function.__name__} requires at least 1 positional argument')
        return dispatch(type(arguments[0]))(*arguments, **named)

    wrapper.register = register
    wrapper.dispatch = dispatch
    wrapper.registry = known
    return update_wrapper(wrapper, function)


class singledispatchmethod:
    def __init__(self, func):
        self.dispatcher = singledispatch(func)
        self.func = func

    def register(self, cls, method=None):
        return self.dispatcher.register(cls, method)

    def __get__(self, instance, owner=None):
        def method(*arguments, **named):
            function = self.dispatcher.dispatch(type(arguments[0]))
            return function.__get__(instance, owner)(*arguments, **named)
        return update_wrapper(method, self.func)

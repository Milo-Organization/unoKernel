"""More kinds of collections."""

import sys as _sys
from operator import itemgetter as _itemgetter


class defaultdict(dict):
    def __init__(self, default_factory=None, /, *arguments, **named):
        if default_factory is not None and not callable(default_factory):
            raise TypeError('first argument must be callable or None')
        super().__init__(*arguments, **named)
        self.default_factory = default_factory

    def __missing__(self, key):
        if self.default_factory is None:
            raise KeyError(key)
        value = self[key] = self.default_factory()
        return value

    def __repr__(self):
        return f'defaultdict({self.default_factory!r}, {dict(self)!r})'

    def copy(self):
        return type(self)(self.default_factory, self)

    __copy__ = copy


class OrderedDict(dict):
    def move_to_end(self, key, last=True):
        value = self.pop(key)
        if last:
            self[key] = value
        else:
            rest = list(self.items())
            self.clear()
            self[key] = value
            self.update(rest)

    def popitem(self, last=True):
        if last:
            return super().popitem()
        if not self:
            raise KeyError('dictionary is empty')
        key = next(iter(self))
        return key, self.pop(key)

    def __eq__(self, other):
        if isinstance(other, OrderedDict):
            return list(self.items()) == list(other.items())
        return dict(self) == other

    def __repr__(self):
        return f'{type(self).__name__}({dict(self)!r})' if self else f'{type(self).__name__}()'

    def copy(self):
        return type(self)(self)


class Counter(dict):
    def __init__(self, iterable=None, /, **named):
        super().__init__()
        self.update(iterable, **named)

    def __missing__(self, key):
        return 0

    def update(self, iterable=None, /, **named):
        if iterable is not None:
            if hasattr(iterable, 'items'):
                for key, count in iterable.items():
                    self[key] = self.get(key, 0) + count
            else:
                get = self.get
                for key in iterable:
                    self[key] = get(key, 0) + 1
        if named:
            self.update(named)

    def subtract(self, iterable=None, /, **named):
        if iterable is not None:
            pairs = iterable.items() if hasattr(iterable, 'items') else Counter(iterable).items()
            for key, count in pairs:
                self[key] = self[key] - count
        if named:
            self.subtract(named)

    def most_common(self, n=None):
        pairs = sorted(self.items(), key=_itemgetter(1), reverse=True)
        return pairs if n is None else pairs[:n]

    def elements(self):
        for key, count in self.items():
            for _ in range(count):
                yield key

    def total(self):
        return sum(self.values())

    def copy(self):
        return type(self)(self)

    @classmethod
    def fromkeys(cls, iterable, v=None):
        raise NotImplementedError('Counter.fromkeys() is undefined.  Use Counter(iterable) instead.')

    def _with(self, other, action):
        result = Counter()
        for key in list(self) + [key for key in other if key not in self]:
            count = action(self[key], other[key])
            if count > 0:
                result[key] = count
        return result

    def __add__(self, other):
        return self._with(other, lambda a, b: a + b)

    def __sub__(self, other):
        return self._with(other, lambda a, b: a - b)

    def __and__(self, other):
        return self._with(other, min)

    def __or__(self, other):
        return self._with(other, max)

    def __pos__(self):
        return self + Counter()

    def __neg__(self):
        return Counter() - self

    def __eq__(self, other):
        if not isinstance(other, Counter):
            return NotImplemented
        return all(self[key] == other[key] for key in list(self) + list(other))

    def __le__(self, other):
        return all(self[key] <= other[key] for key in list(self) + list(other))

    def __ge__(self, other):
        return other <= self

    def __lt__(self, other):
        return self <= other and self != other

    def __gt__(self, other):
        return other < self

    def __repr__(self):
        if not self:
            return f'{type(self).__name__}()'
        try:
            pairs = dict(self.most_common())
        except TypeError:
            pairs = dict(self)
        return f'{type(self).__name__}({pairs!r})'


class deque:
    """The items are in a list, with free room in front."""

    def __init__(self, iterable=(), maxlen=None):
        if maxlen is not None and maxlen < 0:
            raise ValueError('maxlen must be non-negative')
        self.maxlen = maxlen
        self._items = []
        self._start = 0
        self.extend(iterable)

    def _tidy(self):
        if self._start > 32 and self._start * 2 > len(self._items):
            del self._items[:self._start]
            self._start = 0

    def append(self, value):
        self._items.append(value)
        if self.maxlen is not None and len(self) > self.maxlen:
            self.popleft()

    def appendleft(self, value):
        if self.maxlen == 0:
            return
        if self._start == 0:
            room = len(self._items) + 8
            self._items[:0] = [None] * room
            self._start = room
        self._start -= 1
        self._items[self._start] = value
        if self.maxlen is not None and len(self) > self.maxlen:
            self.pop()

    def pop(self):
        if not self:
            raise IndexError('pop from an empty deque')
        return self._items.pop()

    def popleft(self):
        if not self:
            raise IndexError('pop from an empty deque')
        value = self._items[self._start]
        self._items[self._start] = None
        self._start += 1
        self._tidy()
        return value

    def extend(self, iterable):
        if iterable is self:
            iterable = list(self)
        for value in iterable:
            self.append(value)

    def extendleft(self, iterable):
        if iterable is self:
            iterable = list(self)
        for value in iterable:
            self.appendleft(value)

    def rotate(self, n=1):
        items = list(self)
        if items:
            n %= len(items)
            self._items = items[-n:] + items[:-n] if n else items
            self._start = 0

    def _place(self, index):
        if index < 0:
            index += len(self)
        if not 0 <= index < len(self):
            raise IndexError('deque index out of range')
        return self._start + index

    def __getitem__(self, index):
        return self._items[self._place(index)]

    def __setitem__(self, index, value):
        self._items[self._place(index)] = value

    def __delitem__(self, index):
        del self._items[self._place(index)]

    def insert(self, index, value):
        if self.maxlen is not None and len(self) >= self.maxlen:
            raise IndexError('deque already at its maximum size')
        items = list(self)
        items.insert(index, value)
        self._items, self._start = items, 0

    def remove(self, value):
        try:
            del self[list(self).index(value)]
        except ValueError:
            raise ValueError(f'{value!r} is not in deque') from None

    def index(self, value, *limits):
        return list(self).index(value, *limits)

    def count(self, value):
        return list(self).count(value)

    def clear(self):
        self._items = []
        self._start = 0

    def reverse(self):
        self._items = list(self)[::-1]
        self._start = 0

    def copy(self):
        return type(self)(self, self.maxlen)

    __copy__ = copy

    def __len__(self):
        return len(self._items) - self._start

    def __iter__(self):
        return iter(self._items[self._start:])

    def __reversed__(self):
        return reversed(self._items[self._start:])

    def __contains__(self, value):
        return value in self._items[self._start:]

    def __eq__(self, other):
        return isinstance(other, deque) and list(self) == list(other)

    def __lt__(self, other):
        return list(self) < list(other)

    def __add__(self, other):
        result = self.copy()
        result.extend(other)
        return result

    def __iadd__(self, other):
        self.extend(other)
        return self

    def __mul__(self, count):
        return type(self)(list(self) * count, self.maxlen)

    __hash__ = None

    def __repr__(self):
        end = '' if self.maxlen is None else f', maxlen={self.maxlen}'
        return f'deque({list(self)!r}{end})'


def namedtuple(typename, field_names, *, rename=False, defaults=None, module=None):
    if isinstance(field_names, str):
        field_names = field_names.replace(',', ' ').split()
    names = [str(name) for name in field_names]
    seen = set()
    for place, name in enumerate(names):
        is_bad = not name.isidentifier() or name.startswith('_') or name in seen
        if is_bad and rename:
            names[place] = f'_{place}'
        elif not name.isidentifier():
            raise ValueError('Type names and field names must be valid identifiers: ' + repr(name))
        elif name.startswith('_'):
            raise ValueError('Field names cannot start with an underscore: ' + repr(name))
        elif name in seen:
            raise ValueError('Encountered duplicate field name: ' + repr(name))
        seen.add(name)
    names = tuple(names)
    defaults = tuple(defaults or ())
    if len(defaults) > len(names):
        raise TypeError('Got more default values than field names')
    start = {name: value for name, value in zip(names[len(names) - len(defaults):], defaults)}
    count = len(names)
    shown = ', '.join(names)

    def __new__(cls, *values, **named):
        if len(values) != count or named:
            if len(values) > count:
                raise TypeError(f'{typename}.__new__() takes {count + 1} positional arguments '
                                f'but {len(values) + 1} were given')
            values = list(values)
            for name in names[len(values):]:
                if name in named:
                    values.append(named.pop(name))
                elif name in start:
                    values.append(start[name])
                else:
                    raise TypeError(f'{typename}.__new__() missing 1 required '
                                    f"positional argument: '{name}'")
            if named:
                raise TypeError(f'{typename}.__new__() got an unexpected keyword argument '
                                f"'{next(iter(named))}'")
        return tuple.__new__(cls, values)

    def _make(cls, iterable):
        values = tuple(iterable)
        if len(values) != count:
            raise TypeError(f'Expected {count} arguments, got {len(values)}')
        return tuple.__new__(cls, values)

    def _replace(self, /, **named):
        values = [named.pop(name, value) for name, value in zip(names, self)]
        if named:
            raise TypeError(f'Got unexpected field names: {list(named)!r}')
        return self._make(values)

    def _asdict(self):
        return dict(zip(names, self))

    def __repr__(self):
        parts = ', '.join(f'{name}={value!r}' for name, value in zip(names, self))
        return f'{type(self).__name__}({parts})'

    def __getnewargs__(self):
        return tuple(self)

    fields = {
        '__doc__': f'{typename}({shown})', '__slots__': (), '_fields': names,
        '_field_defaults': start, '__match_args__': names, '__new__': __new__,
        '_make': classmethod(_make), '_replace': _replace, '__replace__': _replace,
        '_asdict': _asdict, '__repr__': __repr__, '__getnewargs__': __getnewargs__,
    }
    for place, name in enumerate(names):
        fields[name] = property(_itemgetter(place), doc=f'Alias for field number {place}')
    if module is not None:
        fields['__module__'] = module
    return type(typename, (tuple,), fields)


class ChainMap:
    def __init__(self, *maps):
        self.maps = list(maps) or [{}]

    def __getitem__(self, key):
        for one in self.maps:
            if key in one:
                return one[key]
        return self.__missing__(key)

    def __missing__(self, key):
        raise KeyError(key)

    def get(self, key, default=None):
        return self[key] if key in self else default

    def _all(self):
        result = {}
        for one in reversed(self.maps):
            result.update(one)
        return result

    def __len__(self):
        return len(self._all())

    def __iter__(self):
        return iter(self._all())

    def __contains__(self, key):
        return any(key in one for one in self.maps)

    def __bool__(self):
        return any(self.maps)

    def __setitem__(self, key, value):
        self.maps[0][key] = value

    def __delitem__(self, key):
        if key not in self.maps[0]:
            raise KeyError(f'Key not found in the first mapping: {key!r}')
        del self.maps[0][key]

    def keys(self):
        return self._all().keys()

    def values(self):
        return self._all().values()

    def items(self):
        return self._all().items()

    def new_child(self, m=None, **named):
        return type(self)({**(m or {}), **named} if named or m is None else m, *self.maps)

    @property
    def parents(self):
        return type(self)(*self.maps[1:])

    def __eq__(self, other):
        return self._all() == (other._all() if isinstance(other, ChainMap) else other)

    def __repr__(self):
        return f"{type(self).__name__}({', '.join(map(repr, self.maps))})"


class UserDict(dict):
    @property
    def data(self):
        return self


class UserList(list):
    @property
    def data(self):
        return self


class UserString(str):
    @property
    def data(self):
        return str(self)

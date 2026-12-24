"""What different collections have in common."""

from abc import ABCMeta, abstractmethod


_FUNCTIONS = ('function', 'builtin_function_or_method', 'method', 'type')


def _needs(*names):
    def hook(cls, other):
        # Only for the class itself, not for those that come from it.
        if cls.__dict__.get('_own_hook') is not True:
            return NotImplemented
        for name in names:
            found = None
            for one in other.__mro__:
                if name in one.__dict__:
                    found = one.__dict__[name]
                    break
            if found is None and (name != '__call__' or other.__name__ not in _FUNCTIONS):
                return NotImplemented
        return True
    return classmethod(hook)


class Hashable(metaclass=ABCMeta):
    _own_hook = True
    __subclasshook__ = _needs('__hash__')

    @abstractmethod
    def __hash__(self):
        return 0


class Iterable(metaclass=ABCMeta):
    _own_hook = True
    __subclasshook__ = _needs('__iter__')

    def __class_getitem__(cls, item):
        return cls

    @abstractmethod
    def __iter__(self):
        yield from ()


class Iterator(Iterable):
    _own_hook = True
    __subclasshook__ = _needs('__iter__', '__next__')

    @abstractmethod
    def __next__(self):
        raise StopIteration

    def __iter__(self):
        return self


class Generator(Iterator):
    _own_hook = True
    __subclasshook__ = _needs('__iter__', '__next__', 'send', 'throw', 'close')


class Reversible(Iterable):
    _own_hook = True
    __subclasshook__ = _needs('__reversed__', '__iter__')


class Sized(metaclass=ABCMeta):
    _own_hook = True
    __subclasshook__ = _needs('__len__')

    @abstractmethod
    def __len__(self):
        return 0


class Container(metaclass=ABCMeta):
    _own_hook = True
    __subclasshook__ = _needs('__contains__')

    @abstractmethod
    def __contains__(self, value):
        return False


class Callable(metaclass=ABCMeta):
    _own_hook = True
    __subclasshook__ = _needs('__call__')

    def __class_getitem__(cls, item):
        return cls

    @abstractmethod
    def __call__(self, *arguments, **named):
        return False


class Collection(Sized, Iterable, Container):
    _own_hook = True
    __subclasshook__ = _needs('__len__', '__iter__', '__contains__')


class Sequence(Reversible, Collection):
    @abstractmethod
    def __getitem__(self, index):
        raise IndexError

    def __iter__(self):
        for place in range(len(self)):
            yield self[place]

    def __contains__(self, value):
        return any(one is value or one == value for one in self)

    def __reversed__(self):
        for place in reversed(range(len(self))):
            yield self[place]

    def index(self, value, start=0, stop=None):
        for place in range(start, len(self) if stop is None else stop):
            if self[place] == value:
                return place
        raise ValueError

    def count(self, value):
        return sum(1 for one in self if one is value or one == value)


class MutableSequence(Sequence):
    @abstractmethod
    def __setitem__(self, index, value):
        raise IndexError

    @abstractmethod
    def __delitem__(self, index):
        raise IndexError

    @abstractmethod
    def insert(self, index, value):
        raise IndexError

    def append(self, value):
        self.insert(len(self), value)

    def clear(self):
        while len(self):
            self.pop()

    def reverse(self):
        n = len(self)
        for place in range(n // 2):
            self[place], self[n - place - 1] = self[n - place - 1], self[place]

    def extend(self, values):
        for value in list(values):
            self.append(value)

    def pop(self, index=-1):
        value = self[index]
        del self[index]
        return value

    def remove(self, value):
        del self[self.index(value)]

    def __iadd__(self, values):
        self.extend(values)
        return self


class Set(Collection):
    @classmethod
    def _from_iterable(cls, values):
        return cls(values)

    def __le__(self, other):
        return len(self) <= len(other) and all(one in other for one in self)

    def __lt__(self, other):
        return len(self) < len(other) and self <= other

    def __ge__(self, other):
        return len(self) >= len(other) and all(one in self for one in other)

    def __gt__(self, other):
        return len(self) > len(other) and self >= other

    def __eq__(self, other):
        if not isinstance(other, Set):
            return NotImplemented
        return len(self) == len(other) and self <= other

    def __and__(self, other):
        return self._from_iterable(one for one in other if one in self)

    __rand__ = __and__

    def __or__(self, other):
        return self._from_iterable([*self, *other])

    __ror__ = __or__

    def __sub__(self, other):
        return self._from_iterable(one for one in self if one not in other)

    def __xor__(self, other):
        return (self - other) | (other - self)

    def isdisjoint(self, other):
        return not any(one in self for one in other)


class MutableSet(Set):
    @abstractmethod
    def add(self, value):
        raise NotImplementedError

    @abstractmethod
    def discard(self, value):
        raise NotImplementedError

    def remove(self, value):
        if value not in self:
            raise KeyError(value)
        self.discard(value)

    def pop(self):
        for value in self:
            self.discard(value)
            return value
        raise KeyError

    def clear(self):
        for value in list(self):
            self.discard(value)

    def __ior__(self, other):
        for value in other:
            self.add(value)
        return self

    def __iand__(self, other):
        for value in list(self):
            if value not in other:
                self.discard(value)
        return self

    def __isub__(self, other):
        for value in list(other):
            self.discard(value)
        return self


class Mapping(Collection):
    @abstractmethod
    def __getitem__(self, key):
        raise KeyError

    def get(self, key, default=None):
        try:
            return self[key]
        except KeyError:
            return default

    def __contains__(self, key):
        try:
            self[key]
        except KeyError:
            return False
        return True

    def keys(self):
        return {key: None for key in self}.keys()

    def items(self):
        return {key: self[key] for key in self}.items()

    def values(self):
        return [self[key] for key in self]

    def __eq__(self, other):
        if not isinstance(other, Mapping):
            return NotImplemented
        return dict(self.items()) == dict(other.items())


class MutableMapping(Mapping):
    _missing = object()

    @abstractmethod
    def __setitem__(self, key, value):
        raise KeyError

    @abstractmethod
    def __delitem__(self, key):
        raise KeyError

    def pop(self, key, default=_missing):
        try:
            value = self[key]
        except KeyError:
            if default is MutableMapping._missing:
                raise
            return default
        del self[key]
        return value

    def popitem(self):
        for key in self:
            value = self[key]
            del self[key]
            return key, value
        raise KeyError

    def clear(self):
        while len(self):
            self.popitem()

    def update(self, other=(), /, **named):
        if hasattr(other, 'keys'):
            for key in other.keys():
                self[key] = other[key]
        else:
            for key, value in other:
                self[key] = value
        for key, value in named.items():
            self[key] = value

    def setdefault(self, key, default=None):
        if key not in self:
            self[key] = default
        return self[key]


class MappingView(Sized):
    def __init__(self, mapping):
        self._mapping = mapping

    def __len__(self):
        return len(self._mapping)


class ByteString(Sequence):
    pass


for one in (tuple, list, str, bytes, range):
    Sequence.register(one)
MutableSequence.register(list)
ByteString.register(bytes)
Set.register(set)
Set.register(frozenset)
Set.register(type({}.keys()))
MutableSet.register(set)
Mapping.register(dict)
MutableMapping.register(dict)
del one

"""Bytes that can change."""


class bytearray(list):
    def __init__(self, source=(), encoding=None, errors='strict'):
        if isinstance(source, str):
            if encoding is None:
                raise TypeError('string argument without an encoding')
            source = source.encode(encoding, errors)
        super().__init__(bytes(source))

    @classmethod
    def fromhex(cls, string):
        return cls(bytes.fromhex(string))

    def _check(self, value):
        value = value.__index__()
        if not 0 <= value < 256:
            raise ValueError('byte must be in range(0, 256)')
        return value

    def append(self, item): super().append(self._check(item))
    def insert(self, index, item): super().insert(index, self._check(item))
    def extend(self, iterable): super().extend(bytes(iterable))

    def __iadd__(self, other):
        super().extend(bytes(other))
        return self

    def __imul__(self, count):
        self[:] = bytes(self) * count
        return self

    def __setitem__(self, place, value):
        super().__setitem__(place, bytes(value) if isinstance(place, slice) else self._check(value))

    def __getitem__(self, place):
        result = super().__getitem__(place)
        return bytearray(result) if isinstance(place, slice) else result

    def __contains__(self, value):
        return value in bytes(self)

    def __add__(self, other): return bytearray(bytes(self) + bytes(other))
    def __radd__(self, other): return bytes(other) + bytes(self)
    def __mul__(self, count): return bytearray(bytes(self) * count)
    __rmul__ = __mul__
    def __mod__(self, values): return bytearray(bytes(self) % values)
    def __bytes__(self): return bytes(iter(self))
    def copy(self): return bytearray(self)

    def _is(self, other, action):
        return action(bytes(self), bytes(other)) if isinstance(other, (bytes, bytearray)) else NotImplemented

    def __eq__(self, other): return self._is(other, lambda a, b: a == b)
    def __ne__(self, other): return self._is(other, lambda a, b: a != b)
    def __lt__(self, other): return self._is(other, lambda a, b: a < b)
    def __le__(self, other): return self._is(other, lambda a, b: a <= b)
    def __gt__(self, other): return self._is(other, lambda a, b: a > b)
    def __ge__(self, other): return self._is(other, lambda a, b: a >= b)
    __hash__ = None

    def count(self, *arguments): return bytes(self).count(*arguments)
    def index(self, *arguments): return bytes(self).index(*arguments)

    def __repr__(self):
        return f'bytearray({bytes(self)!r})'

    __str__ = __repr__

    def __getattr__(self, name):
        # Everything else is like for bytes that cannot change.
        action = getattr(bytes(self), name, None)
        if action is None or name.startswith('_'):
            raise AttributeError(f"'bytearray' object has no attribute '{name}'")

        def run(*arguments, **named):
            result = action(*arguments, **named)
            if type(result) is bytes:
                return bytearray(result)
            if type(result) in (list, tuple):
                return type(result)([bytearray(one) for one in result])
            return result
        return run


bytearray.__module__ = 'builtins'

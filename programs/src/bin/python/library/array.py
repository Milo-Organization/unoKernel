"""Lists that only take one kind of number."""

import struct as _struct


class array(list):
    def __init__(self, typecode, initializer=()):
        if typecode not in tuple('bBhHiIlLqQfdu'):
            raise ValueError('bad typecode (must be b, B, u, w, h, H, i, I, l, L, q, Q, f or d)')
        self.typecode = typecode
        self.itemsize = 4 if typecode == 'u' else _struct.calcsize('=' + typecode)
        super().__init__()
        if isinstance(initializer, bytes):
            self.frombytes(initializer)
        else:
            self.extend(initializer)

    def _check(self, value):
        if self.typecode in 'fd':
            return float(value)
        if self.typecode == 'u':
            return value
        try:
            _struct.pack('=' + self.typecode, value)
        except _struct.error as error:
            if hasattr(value, '__index__'):
                raise OverflowError(str(error)) from None
            raise TypeError(f"'{type(value).__name__}' object cannot be interpreted as an integer") from None
        return value

    def append(self, value): super().append(self._check(value))
    def extend(self, values): super().extend([self._check(value) for value in values])
    def insert(self, place, value): super().insert(place, self._check(value))
    def __setitem__(self, place, value):
        super().__setitem__(place, value if isinstance(place, slice) else self._check(value))

    def __getitem__(self, place):
        result = super().__getitem__(place)
        return array(self.typecode, result) if isinstance(place, slice) else result

    def __add__(self, other): return array(self.typecode, list(self) + list(other))
    def __mul__(self, count): return array(self.typecode, list(self) * count)
    def tolist(self): return list(self)
    fromlist = extend
    def tobytes(self): return _struct.pack(f'={len(self)}{self.typecode}', *self)

    def frombytes(self, data):
        if len(data) % self.itemsize:
            raise ValueError('bytes length not a multiple of item size')
        super().extend(_struct.unpack(f'={len(data) // self.itemsize}{self.typecode}', data))

    def byteswap(self):
        data = _struct.pack(f'>{len(self)}{self.typecode}', *self)
        self[:] = _struct.unpack(f'<{len(self)}{self.typecode}', data)

    def __repr__(self):
        return f"array('{self.typecode}'{', ' + repr(list(self)) if self else ''})"


ArrayType = array

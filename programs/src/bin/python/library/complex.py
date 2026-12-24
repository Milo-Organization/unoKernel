"""Numbers with a second part, for the square root of -1."""

import math as _math


def _part(value):
    text = repr(value)
    return text[:-2] if text.endswith('.0') else text


class complex:
    __slots__ = ('real', 'imag')

    def __new__(cls, real=0.0, imag=0.0):
        if type(real) is str:
            real, imag = _read(real)
        self = object.__new__(cls)
        set = object.__setattr__
        if type(real) is not float and hasattr(real, '__complex__'):
            real = real.__complex__()
        if isinstance(real, complex) or isinstance(imag, complex):
            real, imag = real + imag * complex(0.0, 1.0) if isinstance(imag, complex) else real + imag * _i, 0.0
            real, imag = real.real, real.imag
        set(self, 'real', _float(real))
        set(self, 'imag', _float(imag))
        return self

    def __setattr__(self, name, value):
        raise AttributeError('readonly attribute')

    def __repr__(self):
        real, imag = self.real, self.imag
        end = _part(imag) + 'j'
        if real == 0 and _math.copysign(1.0, real) > 0:
            return end
        sign = '' if end[0] in '+-' else '+'
        return f'({_part(real)}{sign}{end})'

    __str__ = __repr__

    def __format__(self, spec):
        if not spec:
            return str(self)
        import re
        fill, sign, rest = re.fullmatch(r'((?:.?[<>^])?)([+ -]?)(.*)', spec).groups()
        width = re.match(r'\d*', rest)[0]
        rest = rest[len(width):]
        text = format(self.real, sign + rest) + format(self.imag, '+' + rest) + 'j'
        return format(text, (fill or '>') + width) if width else text

    def __hash__(self):
        return hash(self.real) if self.imag == 0 else hash((self.real, self.imag))

    def __bool__(self):
        return self.real != 0 or self.imag != 0

    def __complex__(self):
        return self

    def conjugate(self):
        return complex(self.real, -self.imag)

    def __eq__(self, other):
        if type(other) is complex:
            return self.real == other.real and self.imag == other.imag
        return self.imag == 0 and self.real == other if isinstance(other, (int, float)) else NotImplemented

    def __add__(self, other):
        if type(other) is complex:
            return complex(self.real + other.real, self.imag + other.imag)
        return complex(self.real + other, self.imag) if isinstance(other, (int, float)) else NotImplemented

    __radd__ = __add__

    def __sub__(self, other):
        if type(other) is complex:
            return complex(self.real - other.real, self.imag - other.imag)
        return complex(self.real - other, self.imag) if isinstance(other, (int, float)) else NotImplemented

    def __rsub__(self, other):
        return complex(other - self.real, -self.imag) if isinstance(other, (int, float)) else NotImplemented

    def __mul__(self, other):
        a, b = self.real, self.imag
        if type(other) is complex:
            c, d = other.real, other.imag
            return complex(a * c - b * d, a * d + b * c)
        return complex(a * other, b * other) if isinstance(other, (int, float)) else NotImplemented

    __rmul__ = __mul__

    def __truediv__(self, other):
        if isinstance(other, (int, float)):
            if other == 0:
                raise ZeroDivisionError('division by zero')
            return complex(self.real / other, self.imag / other)
        if type(other) is not complex:
            return NotImplemented
        a, b, c, d = self.real, self.imag, other.real, other.imag
        if c == 0 and d == 0:
            raise ZeroDivisionError('division by zero')
        if abs(c) >= abs(d):
            ratio = d / c
            below = c + d * ratio
            return complex((a + b * ratio) / below, (b - a * ratio) / below)
        ratio = c / d
        below = c * ratio + d
        return complex((a * ratio + b) / below, (b * ratio - a) / below)

    def __rtruediv__(self, other):
        return complex(other) / self if isinstance(other, (int, float)) else NotImplemented

    def __pow__(self, power, modulo=None):
        if isinstance(power, (int, float)):
            if power == int(power) and abs(power) <= 100:
                left = abs(int(power))
                result, base = complex(1.0), self
                while left:
                    if left & 1:
                        result = result * base
                    base = base * base
                    left >>= 1
                return result if power >= 0 else complex(1.0) / result
            power = complex(power)
        elif type(power) is not complex:
            return NotImplemented
        if not power:
            return complex(1.0)
        if not self:
            if power.imag or power.real < 0:
                raise ZeroDivisionError('zero to a negative or complex power')
            return complex(0.0)
        size, angle = abs(self), _math.atan2(self.imag, self.real)
        length = size ** power.real
        turn = angle * power.real
        if power.imag:
            length /= _math.exp(angle * power.imag)
            turn += power.imag * _math.log(size)
        return complex(length * _math.cos(turn), length * _math.sin(turn))

    def __rpow__(self, base):
        return complex(base) ** self if isinstance(base, (int, float)) else NotImplemented

    def __neg__(self): return complex(-self.real, -self.imag)
    def __pos__(self): return self
    def __abs__(self): return _math.hypot(self.real, self.imag)


def _float(value):
    if type(value) is float:
        return value
    if isinstance(value, str) or not hasattr(value, '__float__') and not hasattr(value, '__index__'):
        raise TypeError(f"complex() argument must be a string or a number, not {type(value).__name__}")
    return float(value)


def _read(text):
    import re
    number = r'(?:(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?|inf|nan|infinity)'
    inside = text.strip()
    if inside.startswith('(') and inside.endswith(')'):
        inside = inside[1:-1].strip()
    found = re.fullmatch(rf'([+-]?{number}(?![jJ\d.]))?(?:([+-]?{number}?)[jJ])?', inside, re.I)
    if found is None or not inside or found[1] and found[2] is not None and found[2][:1] not in ('+', '-'):
        raise ValueError('complex() arg is a malformed string')
    imag = found[2]
    if imag in ('', '+', '-'):
        imag += '1'
    return float(found[1] or 0.0), float(imag or 0.0)


complex.__module__ = 'builtins'
_i = complex(0.0, 1.0)

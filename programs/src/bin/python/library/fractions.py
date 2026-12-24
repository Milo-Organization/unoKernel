"""Numbers like 1/3, without rounding."""

import math as _math
import re as _re
from decimal import Decimal as _Decimal
from numbers import Rational as _Rational


class Fraction(_Rational):
    __slots__ = ('_numerator', '_denominator')

    def __new__(cls, numerator=0, denominator=None):
        self = object.__new__(cls)
        if denominator is None:
            if type(numerator) is int:
                self._numerator, self._denominator = numerator, 1
                return self
            if isinstance(numerator, (Fraction, int)):
                numerator, denominator = numerator.numerator, numerator.denominator
            elif isinstance(numerator, (float, _Decimal)):
                numerator, denominator = numerator.as_integer_ratio()
            elif isinstance(numerator, str):
                found = _re.fullmatch(r'\s*([+-]?)(?=\d|\.\d)(\d*|\d+(?:_\d+)*)(?:/(\d+)|(?:\.(\d*))?(?:[eE]([+-]?\d+))?)\s*', numerator)
                if found is None:
                    raise ValueError(f'Invalid literal for Fraction: {numerator!r}')
                sign, whole, below, part, power = found.groups()
                part = part or ''
                numerator = int((whole + part) or 0)
                denominator = int(below) if below else 10 ** len(part)
                power = int(power or 0)
                numerator *= 10 ** max(power, 0)
                denominator *= 10 ** max(-power, 0)
                numerator = -numerator if sign == '-' else numerator
            else:
                raise TypeError('argument should be a string or a Rational instance '
                                'or have the as_integer_ratio() method')
        elif isinstance(numerator, (int, Fraction)) and isinstance(denominator, (int, Fraction)):
            numerator, denominator = (numerator.numerator * denominator.denominator,
                                      denominator.numerator * numerator.denominator)
        else:
            raise TypeError('both arguments should be Rational instances')
        if denominator == 0:
            raise ZeroDivisionError(f'Fraction({numerator}, 0)')
        common = _math.gcd(numerator, denominator)
        if denominator < 0:
            common = -common
        self._numerator, self._denominator = numerator // common, denominator // common
        return self

    numerator = property(lambda self: self._numerator)
    denominator = property(lambda self: self._denominator)

    @classmethod
    def from_float(cls, f):
        return cls(*f.as_integer_ratio())

    from_decimal = from_float

    def as_integer_ratio(self):
        return self._numerator, self._denominator

    def is_integer(self):
        return self._denominator == 1

    def limit_denominator(self, max_denominator=1000000):
        if max_denominator < 1:
            raise ValueError('max_denominator should be at least 1')
        if self._denominator <= max_denominator:
            return Fraction(self)
        # Steps through the best guesses, each closer than the one before.
        p0, q0, p1, q1 = 0, 1, 1, 0
        n, d = self._numerator, self._denominator
        while True:
            a = n // d
            q2 = q0 + a * q1
            if q2 > max_denominator:
                break
            p0, q0, p1, q1 = p1, q1, p0 + a * p1, q2
            n, d = d, n - a * d
        k = (max_denominator - q0) // q1
        if 2 * d * (q0 + k * q1) <= self._denominator:
            return Fraction(p1, q1)
        return Fraction(p0 + k * p1, q0 + k * q1)

    def __repr__(self):
        return f'Fraction({self._numerator}, {self._denominator})'

    def __str__(self):
        return str(self._numerator) if self._denominator == 1 else f'{self._numerator}/{self._denominator}'

    def __format__(self, spec):
        return format(float(self), spec) if spec and spec[-1] in 'eEfFgG%' else format(str(self), spec)

    def _with(self, other, exact, rough):
        if isinstance(other, int):
            return exact(self, Fraction(other))
        if isinstance(other, Fraction):
            return exact(self, other)
        if isinstance(other, float):
            return rough(float(self), other)
        return NotImplemented

    def _add(a, b):
        return Fraction(a._numerator * b._denominator + b._numerator * a._denominator, a._denominator * b._denominator)

    def _subtract(a, b):
        return Fraction(a._numerator * b._denominator - b._numerator * a._denominator, a._denominator * b._denominator)

    def _multiply(a, b):
        return Fraction(a._numerator * b._numerator, a._denominator * b._denominator)

    def _divide(a, b):
        return Fraction(a._numerator * b._denominator, a._denominator * b._numerator)

    def _floor(a, b):
        return a._numerator * b._denominator // (a._denominator * b._numerator)

    def __add__(self, other): return self._with(other, Fraction._add, lambda a, b: a + b)
    def __radd__(self, other): return self._with(other, Fraction._add, lambda a, b: b + a)
    def __sub__(self, other): return self._with(other, Fraction._subtract, lambda a, b: a - b)
    def __rsub__(self, other): return self._with(other, lambda a, b: b._subtract(a), lambda a, b: b - a)
    def __mul__(self, other): return self._with(other, Fraction._multiply, lambda a, b: a * b)
    def __rmul__(self, other): return self._with(other, Fraction._multiply, lambda a, b: b * a)
    def __truediv__(self, other): return self._with(other, Fraction._divide, lambda a, b: a / b)
    def __rtruediv__(self, other): return self._with(other, lambda a, b: b._divide(a), lambda a, b: b / a)
    def __floordiv__(self, other): return self._with(other, Fraction._floor, lambda a, b: a // b)
    def __rfloordiv__(self, other): return self._with(other, lambda a, b: b._floor(a), lambda a, b: b // a)
    def __mod__(self, other): return self._with(other, lambda a, b: a - b * a._floor(b), lambda a, b: a % b)
    def __rmod__(self, other): return self._with(other, lambda a, b: b - a * b._floor(a), lambda a, b: b % a)

    def __divmod__(self, other):
        return self // other, self % other

    def __pow__(self, power):
        if isinstance(power, Fraction) and power._denominator == 1:
            power = power._numerator
        if isinstance(power, int):
            if power >= 0:
                return Fraction(self._numerator ** power, self._denominator ** power)
            return Fraction(self._denominator ** -power, self._numerator ** -power)
        return float(self) ** float(power)

    def __rpow__(self, base):
        if self._denominator == 1:
            return base ** self._numerator
        return float(base) ** float(self)

    def __neg__(self):
        return Fraction(-self._numerator, self._denominator)

    def __pos__(self):
        return Fraction(self._numerator, self._denominator)

    def __abs__(self):
        return Fraction(abs(self._numerator), self._denominator)

    def __float__(self):
        return self._numerator / self._denominator

    def __int__(self):
        return -(-self._numerator // self._denominator) if self._numerator < 0 else self._numerator // self._denominator

    __trunc__ = __int__

    def __floor__(self):
        return self._numerator // self._denominator

    def __ceil__(self):
        return -(-self._numerator // self._denominator)

    def __round__(self, ndigits=None):
        if ndigits is None:
            floor, rest = divmod(self._numerator, self._denominator)
            if rest * 2 < self._denominator:
                return floor
            if rest * 2 > self._denominator:
                return floor + 1
            return floor + floor % 2
        shift = 10 ** abs(ndigits)
        return Fraction(round(self * shift), shift) if ndigits > 0 else Fraction(round(self / shift) * shift)

    def __bool__(self):
        return self._numerator != 0

    def __hash__(self):
        if self._denominator == 1:
            return hash(self._numerator)
        try:
            below = pow(self._denominator, -1, 2 ** 61 - 1)
        except ValueError:
            return 314159 if self._numerator > 0 else -314159
        result = hash(hash(abs(self._numerator)) * below)
        return result if self._numerator >= 0 else -result

    def _compare(self, other, action):
        if isinstance(other, (int, Fraction)):
            other = Fraction(other)
            return action(self._numerator * other._denominator, other._numerator * self._denominator)
        if isinstance(other, float):
            return action(float(self), other)
        return NotImplemented

    def __eq__(self, other): return self._compare(other, lambda a, b: a == b)
    def __lt__(self, other): return self._compare(other, lambda a, b: a < b)
    def __le__(self, other): return self._compare(other, lambda a, b: a <= b)
    def __gt__(self, other): return self._compare(other, lambda a, b: a > b)
    def __ge__(self, other): return self._compare(other, lambda a, b: a >= b)

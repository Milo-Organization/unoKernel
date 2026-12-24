"""Numbers with decimal digits, that do not get rounded like floats."""

import math as _math
import re as _re

ROUND_DOWN, ROUND_HALF_UP, ROUND_HALF_EVEN = 'ROUND_DOWN', 'ROUND_HALF_UP', 'ROUND_HALF_EVEN'
ROUND_CEILING, ROUND_FLOOR, ROUND_UP = 'ROUND_CEILING', 'ROUND_FLOOR', 'ROUND_UP'
ROUND_HALF_DOWN, ROUND_05UP = 'ROUND_HALF_DOWN', 'ROUND_05UP'


class DecimalException(ArithmeticError):
    pass


class InvalidOperation(DecimalException):
    pass


class DivisionByZero(DecimalException, ZeroDivisionError):
    pass


class DivisionUndefined(InvalidOperation, ZeroDivisionError):
    pass


class ConversionSyntax(InvalidOperation):
    pass


class Overflow(DecimalException):
    pass


class Inexact(DecimalException):
    pass


class Rounded(DecimalException):
    pass


class Context:
    def __init__(self, prec=28, rounding=ROUND_HALF_EVEN, Emin=-999999, Emax=999999, capitals=1,
                 clamp=0, flags=None, traps=None):
        self.prec, self.rounding, self.Emin, self.Emax = prec, rounding, Emin, Emax
        self.capitals, self.clamp = capitals, clamp

    def copy(self):
        return Context(self.prec, self.rounding, self.Emin, self.Emax, self.capitals, self.clamp)

    def create_decimal(self, num='0'):
        return Decimal(num)._fit(self)

    def __repr__(self):
        return f'Context(prec={self.prec}, rounding={self.rounding}, Emin={self.Emin}, Emax={self.Emax})'


_now = Context()
DefaultContext = Context()
BasicContext = Context(9, ROUND_HALF_UP)
ExtendedContext = Context(9)


def getcontext():
    return _now


def setcontext(context):
    global _now
    _now = context


class localcontext:
    def __init__(self, ctx=None, **changes):
        self._new = (ctx or _now).copy()
        for name, value in changes.items():
            setattr(self._new, name, value)

    def __enter__(self):
        self._old = _now
        setcontext(self._new)
        return self._new

    def __exit__(self, *error):
        setcontext(self._old)


class DecimalTuple(tuple):
    sign = property(lambda self: self[0])
    digits = property(lambda self: self[1])
    exponent = property(lambda self: self[2])

    def __repr__(self):
        return f'DecimalTuple(sign={self[0]}, digits={self[1]!r}, exponent={self[2]!r})'


def _round(number, drop, sign, rounding):
    """Takes the last digits from a whole number."""
    if drop <= 0:
        return number * 10 ** -drop
    size = 10 ** drop
    whole, rest = divmod(number, size)
    if not rest:
        return whole
    if rounding == ROUND_HALF_EVEN:
        up = rest * 2 > size or rest * 2 == size and whole % 2
    elif rounding == ROUND_HALF_UP:
        up = rest * 2 >= size
    elif rounding == ROUND_HALF_DOWN:
        up = rest * 2 > size
    elif rounding == ROUND_UP:
        up = True
    elif rounding == ROUND_CEILING:
        up = not sign
    elif rounding == ROUND_FLOOR:
        up = sign
    elif rounding == ROUND_05UP:
        up = whole % 5 == 0
    else:
        up = False
    return whole + bool(up)


class Decimal:
    """A sign, a whole number, and how many places the point moves. For numbers that are
    not finite, that is 'F' for infinity and 'n' for something that is no number."""

    __slots__ = ('_sign', '_int', '_exp')

    def __new__(cls, value='0', context=None):
        if isinstance(value, Decimal):
            return _make(value._sign, value._int, value._exp, cls)
        if isinstance(value, int):
            return _make(value < 0, abs(value), 0, cls)
        if isinstance(value, str):
            text = value.strip().replace('_', '')
            found = _re.fullmatch(r'([+-]?)(?:(\d*)(?:\.(\d*))?(?:[eE]([+-]?\d+))?|(inf(?:inity)?)|(s?nan)\d*)', text, _re.I)
            if found is None or not (found[2] or found[3] or found[5] or found[6]):
                raise InvalidOperation([ConversionSyntax])
            sign = found[1] == '-'
            if found[5]:
                return _make(sign, 0, 'F', cls)
            if found[6]:
                return _make(sign, 0, 'n', cls)
            part = found[3] or ''
            return _make(sign, int((found[2] or '') + part or 0), int(found[4] or 0) - len(part), cls)
        if isinstance(value, float):
            if value != value:
                return _make(False, 0, 'n', cls)
            if value in (_math.inf, -_math.inf):
                return _make(value < 0, 0, 'F', cls)
            n, d = value.as_integer_ratio()
            k = d.bit_length() - 1
            return _make(_math.copysign(1.0, value) < 0, abs(n) * 5 ** k, -k, cls)
        if isinstance(value, (tuple, list)):
            sign, digits, exponent = value
            return _make(bool(sign), int(''.join(map(str, digits)) or 0), exponent, cls)
        raise TypeError(f"conversion from {type(value).__name__} to Decimal is not supported")

    @classmethod
    def from_float(cls, f):
        return cls(f)

    def _fit(self, context=None):
        """Rounds to as many digits as the context has."""
        context = context or _now
        if isinstance(self._exp, str):
            return self
        over = len(str(self._int)) - context.prec
        if over <= 0:
            return self
        number, exponent = _round(self._int, over, self._sign, context.rounding), self._exp + over
        if len(str(number)) > context.prec:
            number, exponent = number // 10, exponent + 1
        return _make(self._sign, number, exponent)

    def as_tuple(self):
        return DecimalTuple((int(self._sign), tuple([int(one) for one in str(self._int)]), self._exp))

    def as_integer_ratio(self):
        if isinstance(self._exp, str):
            raise (OverflowError if self._exp == 'F' else ValueError)('cannot convert to integer ratio')
        n, d = self._int * 10 ** max(self._exp, 0), 10 ** max(-self._exp, 0)
        common = _math.gcd(n, d)
        return (-n if self._sign else n) // common, d // common

    def adjusted(self):
        return 0 if isinstance(self._exp, str) else self._exp + len(str(self._int)) - 1

    def is_nan(self): return self._exp == 'n'
    def is_infinite(self): return self._exp == 'F'
    def is_finite(self): return not isinstance(self._exp, str)
    def is_signed(self): return self._sign
    def is_zero(self): return self.is_finite() and self._int == 0

    def __str__(self):
        sign = '-' if self._sign else ''
        if self._exp == 'F':
            return sign + 'Infinity'
        if self._exp == 'n':
            return sign + 'NaN'
        digits = str(self._int)
        point = len(digits) + self._exp
        if self._exp <= 0 and point > -6:
            if self._exp == 0:
                return sign + digits
            if point <= 0:
                return f"{sign}0.{'0' * -point}{digits}"
            return f'{sign}{digits[:point]}.{digits[point:]}'
        if len(digits) > 1:
            digits = f'{digits[0]}.{digits[1:]}'
        return f'{sign}{digits}E{point - 1:+}'

    def __repr__(self):
        return f"Decimal('{self}')"

    def __format__(self, spec):
        found = _re.fullmatch(r'(?:(.)?([<>=^]))?([-+ ]?)(#?)(0?)(\d*)([,_]?)(?:\.(\d+))?([eEfFgGn%]?)', spec)
        if found is None:
            raise ValueError('invalid format string')
        fill, align, sign, _, zero, width, group, places, kind = found.groups()
        value = self
        if kind == '%':
            value = _make(self._sign, self._int, self._exp + 2) if self.is_finite() else self
        if not value.is_finite():
            text = str(abs(value))
        elif kind in ('f', 'F', '%') or not kind and places is None and value._exp <= 0 and value.adjusted() > -7:
            if places is not None:
                value = value.quantize(Decimal((0, (1,), -int(places))), _now.rounding)
            elif value._exp > 0:
                value = _make(value._sign, value._int * 10 ** value._exp, 0)
            digits = str(value._int).rjust(1 - value._exp, '0')
            point = len(digits) + value._exp
            text = digits[:point] + ('.' + digits[point:] if value._exp else '')
        elif kind in ('e', 'E'):
            digits = str(value._int)
            if places is not None:
                drop = len(digits) - int(places) - 1
                value = _make(value._sign, _round(value._int, drop, value._sign, _now.rounding), value._exp + drop)
                digits = str(value._int)
            text = digits[0] + ('.' + digits[1:] if digits[1:] else '') + f'{kind}{value.adjusted():+}'
        else:
            if places is not None:
                value = value._fit(Context(max(int(places), 1), _now.rounding))
            text = str(abs(value))
            if kind == 'g':
                text = text.replace('E', 'e')
        if group:
            whole, dot, rest = text.partition('.')
            text = f'{int(whole):{group}}{dot}{rest}'
        if kind == '%':
            text += '%'
        before = '-' if value._sign else '' if sign in ('', '-') else sign
        room = int(width or 0) - len(before) - len(text)
        if room <= 0:
            return before + text
        if zero and not align:
            align, fill = '=', '0'
        fill = fill or ' '
        align = align or '>'
        if align == '=':
            return before + fill * room + text
        text = before + text
        if align == '<':
            return text + fill * room
        if align == '^':
            return fill * (room // 2) + text + fill * (room - room // 2)
        return fill * room + text

    def quantize(self, exp, rounding=None, context=None):
        exp = _convert(exp)
        if isinstance(self._exp, str) or isinstance(exp._exp, str):
            if self._exp == exp._exp:
                return self
            raise InvalidOperation([InvalidOperation])
        number = _round(self._int, exp._exp - self._exp, self._sign, rounding or (context or _now).rounding)
        if len(str(number)) > (context or _now).prec:
            raise InvalidOperation([InvalidOperation])
        return _make(self._sign, number, exp._exp)

    def normalize(self, context=None):
        value = self._fit(context)
        if isinstance(value._exp, str):
            return value
        number, exponent = value._int, value._exp
        if not number:
            return _make(value._sign, 0, 0)
        while number % 10 == 0:
            number, exponent = number // 10, exponent + 1
        return _make(value._sign, number, exponent)

    def to_integral_value(self, rounding=None, context=None):
        if isinstance(self._exp, str) or self._exp >= 0:
            return self
        return _make(self._sign, _round(self._int, -self._exp, self._sign, rounding or _now.rounding), 0)

    to_integral = to_integral_exact = to_integral_value

    def _whole(self):
        """All of it as a whole number with the same places as another one."""
        return -self._int if self._sign else self._int

    def __add__(self, other):
        other = _convert(other)
        if other is NotImplemented:
            return other
        if isinstance(self._exp, str) or isinstance(other._exp, str):
            if self.is_nan() or other.is_nan():
                return _make(False, 0, 'n')
            if self.is_infinite() and other.is_infinite() and self._sign != other._sign:
                raise InvalidOperation([InvalidOperation])
            return self if self.is_infinite() else other
        exponent = min(self._exp, other._exp)
        total = self._whole() * 10 ** (self._exp - exponent) + other._whole() * 10 ** (other._exp - exponent)
        is_negative = total < 0 or not total and self._sign and other._sign
        return _make(is_negative, abs(total), exponent)._fit()

    __radd__ = __add__

    def __neg__(self):
        if self._exp == 'n':
            return self
        return _make(not self._sign and (self._int != 0 or self._exp == 'F'), self._int, self._exp)._fit()

    def __pos__(self):
        return self._fit()

    def __abs__(self):
        return _make(False, self._int, self._exp)._fit()

    copy_abs = lambda self: _make(False, self._int, self._exp)
    copy_negate = lambda self: _make(not self._sign, self._int, self._exp)

    def __sub__(self, other):
        other = _convert(other)
        return other if other is NotImplemented else self + other.copy_negate()

    def __rsub__(self, other):
        other = _convert(other)
        return other if other is NotImplemented else other - self

    def __mul__(self, other):
        other = _convert(other)
        if other is NotImplemented:
            return other
        sign = self._sign != other._sign
        if isinstance(self._exp, str) or isinstance(other._exp, str):
            if self.is_nan() or other.is_nan():
                return _make(False, 0, 'n')
            if self.is_zero() or other.is_zero():
                raise InvalidOperation([InvalidOperation])
            return _make(sign, 0, 'F')
        return _make(sign, self._int * other._int, self._exp + other._exp)._fit()

    __rmul__ = __mul__

    def __truediv__(self, other):
        other = _convert(other)
        if other is NotImplemented:
            return other
        sign = self._sign != other._sign
        if self.is_nan() or other.is_nan():
            return _make(False, 0, 'n')
        if self.is_infinite():
            if other.is_infinite():
                raise InvalidOperation([InvalidOperation])
            return _make(sign, 0, 'F')
        if other.is_infinite():
            return _make(sign, 0, 0)
        if not other._int:
            if not self._int:
                raise InvalidOperation([DivisionUndefined])
            raise DivisionByZero([DivisionByZero])
        ideal = self._exp - other._exp
        if not self._int:
            return _make(sign, 0, ideal)
        # One more digit than needed, and the last one says if there was a rest.
        shift = max(len(str(other._int)) - len(str(self._int)) + _now.prec + 1, 0)
        number, rest = divmod(self._int * 10 ** shift, other._int)
        exponent = ideal - shift
        if rest:
            if number % 5 == 0:
                number += 1
        else:
            while exponent < ideal and number % 10 == 0:
                number, exponent = number // 10, exponent + 1
        return _make(sign, number, exponent)._fit()

    def __rtruediv__(self, other):
        other = _convert(other)
        return other if other is NotImplemented else other / self

    def __divmod__(self, other):
        other = _convert(other)
        if other is NotImplemented:
            return other
        if not other._int and other.is_finite():
            raise DivisionByZero([DivisionByZero]) if self._int else InvalidOperation([DivisionUndefined])
        if other.is_infinite():
            return _make(self._sign != other._sign, 0, 0), self
        exponent = min(self._exp, other._exp)
        a, b = self._int * 10 ** (self._exp - exponent), other._int * 10 ** (other._exp - exponent)
        whole, rest = divmod(a, b)
        return _make(self._sign != other._sign, whole, 0), _make(self._sign, rest, exponent)._fit()

    def __floordiv__(self, other):
        result = self.__divmod__(other)
        return result if result is NotImplemented else result[0]

    def __mod__(self, other):
        result = self.__divmod__(other)
        return result if result is NotImplemented else result[1]

    def __rfloordiv__(self, other): return _convert(other) // self
    def __rmod__(self, other): return _convert(other) % self
    def __rdivmod__(self, other): return divmod(_convert(other), self)

    def __pow__(self, other, modulo=None):
        other = _convert(other)
        if other is NotImplemented:
            return other
        if modulo is not None:
            return Decimal(pow(int(self), int(other), int(modulo)))
        if other == other.to_integral_value():
            power = int(other)
            if power == 0:
                if not self:
                    raise InvalidOperation([InvalidOperation])
                return Decimal(1)
            old = _now.prec
            with localcontext() as context:
                context.prec += len(str(abs(power))) + 4
                result, base, left = Decimal(1), self, abs(power)
                while left:
                    if left & 1:
                        result = result * base
                    left >>= 1
                    if left:
                        base = base * base
                if power < 0:
                    result = 1 / result
            return result._fit()
        if self._sign:
            raise InvalidOperation([InvalidOperation])
        with localcontext() as context:
            context.prec += 6
            result = (other * self.ln()).exp()
        return result._fit()

    def __rpow__(self, other):
        return _convert(other) ** self

    def sqrt(self, context=None):
        if self._sign and self._int:
            raise InvalidOperation([InvalidOperation])
        if not self._int or self._exp == 'F':
            return self if self._exp == 'F' else _make(self._sign, 0, self._exp // 2)
        prec = (context or _now).prec + 1
        exponent = self._exp // 2
        number = self._int * (10 if self._exp % 2 else 1)
        shift = max(prec - (len(str(number)) + 1) // 2, 0)
        root = _math.isqrt(number * 100 ** shift)
        if root * root == number * 100 ** shift:
            while shift and root % 10 == 0:
                root, shift = root // 10, shift - 1
        elif root % 5 == 0:
            root += 1
        return _make(False, root, exponent - shift)._fit(context)

    def exp(self, context=None):
        with localcontext(context) as inner:
            wanted = inner.prec
            inner.prec += 10 + max(self.adjusted(), 0)
            halves = max(self.adjusted() * 4 + 8, 0)
            x = self / 2 ** halves
            result = part = Decimal(1)
            n = 0
            while part.is_finite() and part and part.adjusted() > -inner.prec - 2:
                n += 1
                part = part * x / n
                result += part
            for _ in range(halves):
                result = result * result
        return result._fit(Context(wanted))

    def ln(self, context=None):
        if self.is_zero():
            return _make(True, 0, 'F')
        if self._sign:
            raise InvalidOperation([InvalidOperation])
        with localcontext(context) as inner:
            wanted = inner.prec
            inner.prec += 10
            # Starts with a float, and gets twice as many right digits each time.
            power = self.adjusted()
            part = self.scaleb(-power)
            result = Decimal(_math.log(float(part)))
            for _ in range(max(inner.prec.bit_length() - 2, 1)):
                guess = result.exp()
                result += 2 * (part - guess) / (part + guess)
            if power:
                result += power * Decimal(10)._ln10()
        return result._fit(Context(wanted))

    def _ln10(self):
        result = Decimal(_math.log(10))
        for _ in range(max(_now.prec.bit_length() - 2, 1)):
            guess = result.exp()
            result += 2 * (10 - guess) / (10 + guess)
        return result

    def log10(self, context=None):
        if self.is_finite() and not self._sign and self.normalize()._int == 1:
            return Decimal(self.normalize()._exp)
        with localcontext(context) as inner:
            wanted = inner.prec
            inner.prec += 6
            result = self.ln() / Decimal(10).ln()
        return result._fit(Context(wanted))

    def scaleb(self, other, context=None):
        return _make(self._sign, self._int, self._exp + int(other))

    def __int__(self):
        if isinstance(self._exp, str):
            raise (OverflowError if self._exp == 'F' else ValueError)(
                f"cannot convert {'infinity' if self._exp == 'F' else 'NaN'} to integer")
        number = self._int * 10 ** self._exp if self._exp >= 0 else self._int // 10 ** -self._exp
        return -number if self._sign else number

    __trunc__ = __int__

    def __float__(self):
        return float(str(self))

    def __floor__(self): return int(self.to_integral_value(ROUND_FLOOR))
    def __ceil__(self): return int(self.to_integral_value(ROUND_CEILING))

    def __round__(self, n=None):
        if n is None:
            return int(self.to_integral_value(ROUND_HALF_EVEN))
        return self.quantize(_make(False, 1, -n), ROUND_HALF_EVEN)

    def __bool__(self):
        return isinstance(self._exp, str) or self._int != 0

    def __hash__(self):
        if isinstance(self._exp, str):
            return hash(float(self))
        prime = 2 ** 61 - 1
        size = pow(10, self._exp, prime) if self._exp >= 0 else pow(pow(10, -1, prime), -self._exp, prime)
        result = self._int * size % prime
        return -result if self._sign else result

    def _compare(self, other):
        """Below, at or above zero, or nothing for no number."""
        if self.is_nan() or other.is_nan():
            return None
        if isinstance(self._exp, str) or isinstance(other._exp, str):
            def rank(one):
                return 0 if one.is_finite() else -1 if one._sign else 1
            return rank(self) - rank(other)
        exponent = min(self._exp, other._exp)
        return self._whole() * 10 ** (self._exp - exponent) - other._whole() * 10 ** (other._exp - exponent)

    def compare(self, other, context=None):
        result = self._compare(_convert(other))
        return _make(False, 0, 'n') if result is None else Decimal((result > 0) - (result < 0))

    def _is(self, other, action):
        if isinstance(other, float):
            other = Decimal(other)
        other = _convert(other)
        if other is NotImplemented:
            return other
        result = self._compare(other)
        return result is not None and action(result)

    def __eq__(self, other): return self._is(other, lambda a: a == 0)
    def __lt__(self, other): return self._is(other, lambda a: a < 0)
    def __le__(self, other): return self._is(other, lambda a: a <= 0)
    def __gt__(self, other): return self._is(other, lambda a: a > 0)
    def __ge__(self, other): return self._is(other, lambda a: a >= 0)

    def max(self, other, context=None):
        other = _convert(other)
        return (self if self >= other else other)._fit()

    def min(self, other, context=None):
        other = _convert(other)
        return (self if self <= other else other)._fit()

    def __copy__(self):
        return self

    def __deepcopy__(self, memo):
        return self


def _make(sign, number, exponent, cls=Decimal):
    self = object.__new__(cls)
    self._sign, self._int, self._exp = bool(sign), number, exponent
    return self


def _convert(value):
    if isinstance(value, Decimal):
        return value
    if isinstance(value, int):
        return _make(value < 0, abs(value), 0)
    return NotImplemented

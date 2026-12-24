"""Kinds of numbers."""


class _Kind(type):
    def __instancecheck__(cls, value):
        return any(isinstance(value, one) for one in cls.__dict__.get('_kinds', ()))

    def __subclasscheck__(cls, other):
        return cls in other.__mro__ or any(issubclass(other, one) for one in cls.__dict__.get('_kinds', ()))


class Number(metaclass=_Kind):
    __slots__ = ()
    _kinds = (int, float)


class Complex(Number):
    __slots__ = ()
    _kinds = (int, float)


class Real(Complex):
    __slots__ = ()
    _kinds = (int, float)


class Rational(Real):
    __slots__ = ()
    _kinds = (int,)


class Integral(Rational):
    __slots__ = ()
    _kinds = (int,)

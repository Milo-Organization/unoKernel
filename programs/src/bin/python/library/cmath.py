"""Math with complex numbers."""

import math as _math
from math import e, inf, nan, pi, tau

infj, nanj = complex(0.0, inf), complex(0.0, nan)


def phase(z): z = complex(z); return _math.atan2(z.imag, z.real)
def polar(z): return abs(complex(z)), phase(z)
def rect(r, phi): return complex(r * _math.cos(phi), r * _math.sin(phi))
def isnan(z): z = complex(z); return z.real != z.real or z.imag != z.imag
def isinf(z): z = complex(z); return _math.isinf(z.real) or _math.isinf(z.imag)
def isfinite(z): return not isnan(z) and not isinf(z)


def isclose(a, b, *, rel_tol=1e-09, abs_tol=0.0):
    return a == b or abs(a - b) <= max(rel_tol * max(abs(a), abs(b)), abs_tol)


def exp(z):
    z = complex(z)
    return rect(_math.exp(z.real), z.imag)


def log(z, base=None):
    z = complex(z)
    result = complex(_math.log(abs(z)), phase(z))
    return result if base is None else result / log(base)


def log10(z):
    return log(z) / _math.log(10)


def sqrt(z):
    z = complex(z)
    if not z:
        return complex(0.0, z.imag)
    size = _math.sqrt((abs(z.real) + abs(z)) / 2)
    other = abs(z.imag) / (2 * size)
    if z.real >= 0:
        return complex(size, _math.copysign(other, z.imag))
    return complex(other, _math.copysign(size, z.imag))


def sin(z):
    z = complex(z)
    return complex(_math.sin(z.real) * _math.cosh(z.imag), _math.cos(z.real) * _math.sinh(z.imag))


def cos(z):
    z = complex(z)
    return complex(_math.cos(z.real) * _math.cosh(z.imag), -_math.sin(z.real) * _math.sinh(z.imag))


def sinh(z):
    z = complex(z)
    return complex(_math.sinh(z.real) * _math.cos(z.imag), _math.cosh(z.real) * _math.sin(z.imag))


def cosh(z):
    z = complex(z)
    return complex(_math.cosh(z.real) * _math.cos(z.imag), _math.sinh(z.real) * _math.sin(z.imag))


def tan(z): return sin(z) / cos(z)
def tanh(z): return sinh(z) / cosh(z)
def atan(z): return 0.5j * (log(1 - 1j * z) - log(1 + 1j * z))
def asin(z): return -1j * log(1j * z + sqrt(1 - complex(z) ** 2))
def acos(z): return pi / 2 - asin(z)

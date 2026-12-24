"""Middles and spreads of numbers."""

import math as _math
from collections import Counter as _Counter
from fractions import Fraction as _Fraction


class StatisticsError(ValueError):
    pass


def _exact(data):
    return [_Fraction(one) for one in data]


def _back(value, data):
    """As the kind of number that the data has."""
    if any(isinstance(one, float) for one in data):
        return float(value)
    if any(isinstance(one, _Fraction) for one in data):
        return value
    return value.numerator if value.denominator == 1 else value.numerator / value.denominator


def _some(data, name, least=1):
    data = list(data)
    if len(data) < least:
        points = 'one data point' if least == 1 else 'two data points'
        raise StatisticsError(f'{name} requires at least {points}')
    return data


def mean(data):
    data = _some(data, 'mean')
    return _back(sum(_exact(data)) / len(data), data)


def fmean(data, weights=None):
    data = _some(data, 'fmean')
    if weights is None:
        return _math.fsum(data) / len(data)
    weights = list(weights)
    if len(weights) != len(data):
        raise StatisticsError('data and weights must be the same length')
    return _math.sumprod(data, weights) / _math.fsum(weights)


def geometric_mean(data):
    data = [float(one) for one in data]
    if not data or any(one < 0 for one in data):
        raise StatisticsError('Must have a non-empty dataset' if not data else 'No negative inputs allowed')
    return _math.exp(_math.fsum([_math.log(one) for one in data]) / len(data)) if all(data) else 0.0


def harmonic_mean(data, weights=None):
    data = _some(data, 'harmonic_mean')
    if any(one < 0 for one in data):
        raise StatisticsError('harmonic mean does not support negative values')
    if 0 in data:
        return 0
    weights = list(weights) if weights is not None else [1] * len(data)
    result = _Fraction(sum(weights)) / sum(_Fraction(weight) / _Fraction(one) for weight, one in zip(weights, data))
    return result if any(isinstance(one, _Fraction) for one in data) else float(result)


def median(data):
    data = sorted(data)
    n = len(data)
    if not n:
        raise StatisticsError('no median for empty data')
    return data[n // 2] if n % 2 else (data[n // 2 - 1] + data[n // 2]) / 2


def median_low(data):
    data = sorted(data)
    if not data:
        raise StatisticsError('no median for empty data')
    return data[(len(data) - 1) // 2]


def median_high(data):
    data = sorted(data)
    if not data:
        raise StatisticsError('no median for empty data')
    return data[len(data) // 2]


def mode(data):
    best = _Counter(iter(data)).most_common(1)
    if not best:
        raise StatisticsError('no mode for empty data')
    return best[0][0]


def multimode(data):
    counts = _Counter(iter(data))
    most = max(counts.values(), default=0)
    return [one for one, count in counts.items() if count == most]


def quantiles(data, *, n=4, method='exclusive'):
    if n < 1:
        raise StatisticsError('n must be at least 1')
    data = sorted(data)
    size = len(data)
    if size < 2:
        if size == 1:
            return data * (n - 1)
        raise StatisticsError('must have at least one data point')
    result = []
    for i in range(1, n):
        if method == 'inclusive':
            j, delta = divmod(i * (size - 1), n)
            result.append((data[j] * (n - delta) + data[j + 1] * delta) / n)
        else:
            j = min(max(i * (size + 1) // n, 1), size - 1)
            delta = i * (size + 1) - j * n
            result.append((data[j - 1] * (n - delta) + data[j] * delta) / n)
    return result


def _squares(data, center):
    exact = _exact(data)
    center = sum(exact) / len(exact) if center is None else _Fraction(center)
    return sum((one - center) ** 2 for one in exact)


def pvariance(data, mu=None):
    data = _some(data, 'pvariance')
    return _back(_squares(data, mu) / len(data), data)


def variance(data, xbar=None):
    data = _some(data, 'variance', 2)
    return _back(_squares(data, xbar) / (len(data) - 1), data)


def _root(value):
    """The float that is closest to the root of a fraction."""
    n, m = value.numerator, value.denominator
    if not n:
        return 0.0
    q = (n.bit_length() - m.bit_length() - 109) // 2
    if q >= 0:
        n, m = n, m << 2 * q
    else:
        n = n << -2 * q
    root = _math.isqrt(n // m)
    # Rounding must see that this was not all.
    root |= root * root * m != n
    return _math.ldexp(float(root), q) if root.bit_length() < 1000 else root * 2.0 ** q


def pstdev(data, mu=None):
    data = _some(data, 'pstdev')
    return _root(_squares(data, mu) / len(data))


def stdev(data, xbar=None):
    data = _some(data, 'stdev', 2)
    return _root(_squares(data, xbar) / (len(data) - 1))


def covariance(x, y, /):
    x, y = list(x), list(y)
    if len(x) != len(y):
        raise StatisticsError('covariance requires that both inputs have same number of data points')
    if len(x) < 2:
        raise StatisticsError('covariance requires at least two data points')
    a, b = _math.fsum(x) / len(x), _math.fsum(y) / len(y)
    return _math.fsum([(one - a) * (two - b) for one, two in zip(x, y)]) / (len(x) - 1)


def correlation(x, y, /, *, method='linear'):
    x, y = list(x), list(y)
    a, b = _math.fsum(x) / len(x), _math.fsum(y) / len(y)
    xy = _math.fsum([(one - a) * (two - b) for one, two in zip(x, y)])
    xx = _math.fsum([(one - a) ** 2 for one in x])
    yy = _math.fsum([(two - b) ** 2 for two in y])
    if not xx or not yy:
        raise StatisticsError('at least one of the inputs is constant')
    return xy / _math.sqrt(xx * yy)


class LinearRegression(tuple):
    slope = property(lambda self: self[0])
    intercept = property(lambda self: self[1])

    def __repr__(self):
        return f'LinearRegression(slope={self[0]!r}, intercept={self[1]!r})'


def linear_regression(x, y, /, *, proportional=False):
    x, y = list(x), list(y)
    a, b = (0.0, 0.0) if proportional else (_math.fsum(x) / len(x), _math.fsum(y) / len(y))
    xy = _math.fsum([(one - a) * (two - b) for one, two in zip(x, y)])
    xx = _math.fsum([(one - a) ** 2 for one in x])
    if not xx:
        raise StatisticsError('x is constant')
    return LinearRegression((xy / xx, 0.0 if proportional else b - xy / xx * a))


class NormalDist:
    def __init__(self, mu=0.0, sigma=1.0):
        if sigma < 0:
            raise StatisticsError('sigma must be non-negative')
        self.mean, self.stdev = float(mu), float(sigma)

    @classmethod
    def from_samples(cls, data):
        data = list(data)
        return cls(fmean(data), stdev(data))

    variance = property(lambda self: self.stdev ** 2)
    median = mode = property(lambda self: self.mean)

    def pdf(self, x):
        return _math.exp((x - self.mean) ** 2 / (-2 * self.variance)) / _math.sqrt(_math.tau * self.variance)

    def cdf(self, x):
        return 0.5 * _math.erfc((self.mean - x) / (self.stdev * _math.sqrt(2)))

    def zscore(self, x):
        return (x - self.mean) / self.stdev

    def samples(self, n, *, seed=None):
        import random
        gauss = random.Random(seed).gauss if seed is not None else random.gauss
        return [gauss(self.mean, self.stdev) for _ in range(n)]

    def __repr__(self):
        return f'NormalDist(mu={self.mean!r}, sigma={self.stdev!r})'

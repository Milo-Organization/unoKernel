"""Random numbers. With the same seed, they are the same as in every other Python."""

import _random
from math import (acos as _acos, cos as _cos, exp as _exp, floor as _floor, gamma as _gamma,
                  log as _log, pi as _pi, sin as _sin, sqrt as _sqrt, tau as _tau)


class Random:
    def __init__(self, x=None):
        self.seed(x)

    def seed(self, a=None, version=2):
        self._next_gauss = None
        if a is None:
            a = int.from_bytes(_random.secret(32), 'big')
        elif isinstance(a, (str, bytes)):
            from hashlib import sha512
            a = a.encode() if isinstance(a, str) else a
            a = int.from_bytes(a + sha512(a).digest(), 'big')
        elif isinstance(a, float):
            a = hash(a)
        elif not isinstance(a, int):
            raise TypeError('The only supported seed types are:\n'
                            'None, int, float, str, bytes, and bytearray.')
        self._own = _random.new(a)

    def getstate(self):
        return 3, _random.state(self._own), self._next_gauss

    def setstate(self, state):
        _, own, self._next_gauss = state
        self._own = _random.restore(own)

    def random(self):
        return _random.random(self._own)

    def getrandbits(self, k):
        return _random.bits(self._own, k)

    def randbytes(self, n):
        return self.getrandbits(n * 8).to_bytes(n, 'little')

    def _below(self, n):
        own, k = self._own, n.bit_length()
        r = _random.bits(own, k)
        while r >= n:
            r = _random.bits(own, k)
        return r

    def randrange(self, start, stop=None, step=1):
        if stop is None:
            start, stop = 0, start
        numbers = range(start, stop, step)
        if not numbers:
            if step == 1:
                raise ValueError(f'empty range in randrange({start}, {stop})')
            raise ValueError(f'empty range in randrange({start}, {stop}, {step})')
        return numbers[self._below(len(numbers))]

    def randint(self, a, b):
        return self.randrange(a, b + 1)

    def choice(self, seq):
        if not len(seq):
            raise IndexError('Cannot choose from an empty sequence')
        return seq[self._below(len(seq))]

    def shuffle(self, x):
        for i in reversed(range(1, len(x))):
            j = self._below(i + 1)
            x[i], x[j] = x[j], x[i]

    def sample(self, population, k, *, counts=None):
        if counts is not None:
            population = [one for one, count in zip(population, counts) for _ in range(count)]
        if isinstance(population, (set, frozenset, dict)):
            raise TypeError('Population must be a sequence.  For dicts or sets, use sorted(d).')
        n = len(population)
        if not 0 <= k <= n:
            raise ValueError('Sample larger than population or is negative')
        result = [None] * k
        size = 21
        if k > 5:
            size += 4 ** -(-_log(k * 3, 4) // 1)
        if n <= size:
            pool = list(population)
            for i in range(k):
                j = self._below(n - i)
                result[i] = pool[j]
                pool[j] = pool[n - i - 1]
        else:
            chosen = set()
            for i in range(k):
                j = self._below(n)
                while j in chosen:
                    j = self._below(n)
                chosen.add(j)
                result[i] = population[j]
        return result

    def choices(self, population, weights=None, *, cum_weights=None, k=1):
        n = len(population)
        if cum_weights is None:
            if weights is None:
                n += 0.0
                return [population[_floor(self.random() * n)] for _ in range(k)]
            cum_weights = []
            total = 0
            for weight in weights:
                total += weight
                cum_weights.append(total)
        elif weights is not None:
            raise TypeError('Cannot specify both weights and cumulative weights')
        if len(cum_weights) != n:
            raise ValueError('The number of weights does not match the population')
        total = cum_weights[-1] + 0.0
        if total <= 0.0:
            raise ValueError('Total of weights must be greater than zero')
        from bisect import bisect
        return [population[bisect(cum_weights, self.random() * total, 0, n - 1)] for _ in range(k)]

    def uniform(self, a, b):
        return a + (b - a) * self.random()

    def triangular(self, low=0.0, high=1.0, mode=None):
        u = self.random()
        try:
            c = 0.5 if mode is None else (mode - low) / (high - low)
        except ZeroDivisionError:
            return low
        if u > c:
            u, c, low, high = 1.0 - u, 1.0 - c, high, low
        return low + (high - low) * _sqrt(u * c)

    def normalvariate(self, mu=0.0, sigma=1.0):
        size = 4 * _exp(-0.5) / _sqrt(2.0)
        while True:
            u1 = self.random()
            u2 = 1.0 - self.random()
            z = size * (u1 - 0.5) / u2
            if z * z / 4.0 <= -_log(u2):
                return mu + z * sigma

    def gauss(self, mu=0.0, sigma=1.0):
        z = self._next_gauss
        self._next_gauss = None
        if z is None:
            angle = self.random() * _tau
            length = _sqrt(-2.0 * _log(1.0 - self.random()))
            z = _cos(angle) * length
            self._next_gauss = _sin(angle) * length
        return mu + z * sigma

    def lognormvariate(self, mu=0.0, sigma=1.0):
        return _exp(self.normalvariate(mu, sigma))

    def expovariate(self, lambd=1.0):
        return -_log(1.0 - self.random()) / lambd

    def paretovariate(self, alpha):
        return (1.0 - self.random()) ** (-1.0 / alpha)

    def weibullvariate(self, alpha, beta):
        return alpha * (-_log(1.0 - self.random())) ** (1.0 / beta)


class SystemRandom(Random):
    def seed(self, *arguments, **named):
        self._next_gauss = None

    def random(self):
        return self.getrandbits(53) * 2.0 ** -53

    def getrandbits(self, k):
        count = (k + 7) // 8
        return int.from_bytes(_random.secret(count), 'big') >> count * 8 - k

    def _below(self, n):
        k = n.bit_length()
        r = self.getrandbits(k)
        while r >= n:
            r = self.getrandbits(k)
        return r


_own = Random()
seed = _own.seed
random = _own.random
uniform = _own.uniform
triangular = _own.triangular
randint = _own.randint
choice = _own.choice
randrange = _own.randrange
sample = _own.sample
shuffle = _own.shuffle
choices = _own.choices
normalvariate = _own.normalvariate
lognormvariate = _own.lognormvariate
expovariate = _own.expovariate
gauss = _own.gauss
paretovariate = _own.paretovariate
weibullvariate = _own.weibullvariate
getstate = _own.getstate
setstate = _own.setstate
getrandbits = _own.getrandbits
randbytes = _own.randbytes

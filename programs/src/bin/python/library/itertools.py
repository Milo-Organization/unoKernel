"""Building blocks for loops."""

import operator as _operator

_missing = object()


def count(start=0, step=1):
    while True:
        yield start
        start += step


def cycle(iterable):
    saved = []
    for one in iterable:
        yield one
        saved.append(one)
    while saved:
        yield from saved


def repeat(object, times=None):
    if times is None:
        while True:
            yield object
    for _ in range(times):
        yield object


def accumulate(iterable, func=_operator.add, *, initial=None):
    iterator = iter(iterable)
    total = initial
    if initial is None:
        try:
            total = next(iterator)
        except StopIteration:
            return
    yield total
    for one in iterator:
        total = func(total, one)
        yield total


def batched(iterable, n, *, strict=False):
    if n < 1:
        raise ValueError('n must be at least one')
    iterator = iter(iterable)
    while batch := tuple(islice(iterator, n)):
        if strict and len(batch) != n:
            raise ValueError('batched(): incomplete batch')
        yield batch


class chain:
    def __init__(self, *iterables):
        self._steps = self._all(iterables)

    @classmethod
    def from_iterable(cls, iterables):
        result = cls()
        result._steps = cls._all(iterables)
        return result

    @staticmethod
    def _all(iterables):
        for one in iterables:
            yield from one

    def __iter__(self):
        return self._steps

    def __next__(self):
        return next(self._steps)


def compress(data, selectors):
    return (one for one, is_in in zip(data, selectors) if is_in)


def dropwhile(predicate, iterable):
    iterator = iter(iterable)
    for one in iterator:
        if not predicate(one):
            yield one
            break
    yield from iterator


def takewhile(predicate, iterable):
    for one in iterable:
        if not predicate(one):
            break
        yield one


def filterfalse(predicate, iterable):
    if predicate is None:
        predicate = bool
    return (one for one in iterable if not predicate(one))


def starmap(function, iterable):
    return (function(*arguments) for arguments in iterable)


def pairwise(iterable):
    iterator = iter(iterable)
    last = next(iterator, _missing)
    for one in iterator:
        yield last, one
        last = one


class groupby:
    def __init__(self, iterable, key=None):
        self._iterator = iter(iterable)
        self._key = key or (lambda one: one)
        self._now = self._found = self._last = _missing
        self._turn = None

    def __iter__(self):
        return self

    def _step(self):
        self._now = next(self._iterator)
        self._found = self._key(self._now)

    def __next__(self):
        self._turn = turn = object()
        while self._found is _missing or self._found == self._last:
            self._step()
        self._last = self._found
        return self._found, self._group(self._found, turn)

    def _group(self, key, turn):
        while self._turn is turn and self._found == key:
            yield self._now
            try:
                self._step()
            except StopIteration:
                return


def islice(iterable, *limits):
    limits = slice(*limits)
    start, stop, step = limits.start or 0, limits.stop, limits.step or 1
    for limit in (start, stop, step):
        if limit is not None and limit < 0:
            raise ValueError('Indices for islice() must be None or an integer: 0 <= x <= sys.maxsize.')
    return _islice(iter(iterable), start, stop, step)


def _islice(iterator, start, stop, step):
    place = 0
    wanted = start
    while stop is None or place < stop:
        try:
            one = next(iterator)
        except StopIteration:
            return
        if place == wanted:
            yield one
            wanted += step
            # Nothing after the end gets taken out.
            if stop is not None and wanted >= stop:
                for _ in range(stop - place - 1):
                    if next(iterator, _missing) is _missing:
                        return
                return
        place += 1


def tee(iterable, n=2):
    iterator = iter(iterable)
    waiting = [[] for _ in range(n)]

    def one(own):
        place = 0
        while True:
            if place == len(own):
                try:
                    value = next(iterator)
                except StopIteration:
                    return
                for other in waiting:
                    other.append(value)
            yield own[place]
            own[place] = None
            place += 1
    return tuple(one(own) for own in waiting)


def zip_longest(*iterables, fillvalue=None):
    iterators = [iter(one) for one in iterables]
    left = len(iterators)
    while left:
        values = []
        for place, iterator in enumerate(iterators):
            value = fillvalue if iterator is None else next(iterator, _missing)
            if value is _missing:
                left -= 1
                iterators[place] = None
                value = fillvalue
                if not left:
                    return
            values.append(value)
        yield tuple(values)


def product(*iterables, repeat=1):
    pools = [tuple(one) for one in iterables] * repeat
    counts = [0] * len(pools)
    if not all(pools):
        return
    values = [pool[0] for pool in pools]
    while True:
        yield tuple(values)
        for place in reversed(range(len(pools))):
            counts[place] += 1
            if counts[place] < len(pools[place]):
                values[place] = pools[place][counts[place]]
                break
            counts[place] = 0
            values[place] = pools[place][0]
        else:
            return


def permutations(iterable, r=None):
    pool = tuple(iterable)
    n = len(pool)
    r = n if r is None else r
    if r > n:
        return

    def go(chosen):
        if len(chosen) == r:
            yield tuple([pool[place] for place in chosen])
            return
        for place in range(n):
            if place not in chosen:
                yield from go(chosen + [place])
    yield from go([])


def combinations(iterable, r):
    pool = tuple(iterable)
    n = len(pool)
    if r > n:
        return
    places = list(range(r))
    while True:
        yield tuple([pool[place] for place in places])
        for at in reversed(range(r)):
            if places[at] != at + n - r:
                break
        else:
            return
        places[at] += 1
        for after in range(at + 1, r):
            places[after] = places[after - 1] + 1


def combinations_with_replacement(iterable, r):
    pool = tuple(iterable)
    n = len(pool)
    if not n and r:
        return
    places = [0] * r
    while True:
        yield tuple([pool[place] for place in places])
        for at in reversed(range(r)):
            if places[at] != n - 1:
                break
        else:
            return
        places[at:] = [places[at] + 1] * (r - at)

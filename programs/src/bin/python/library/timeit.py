"""Measures how long code takes."""

import time as _time

default_timer = _time.perf_counter


class Timer:
    def __init__(self, stmt='pass', setup='pass', timer=default_timer, globals=None):
        self._names = {} if globals is None else dict(globals)
        self._stmt, self._setup, self._timer = [
            compile(one, '<timeit>', 'exec') if isinstance(one, str) else one for one in (stmt, setup)] + [timer]

    def timeit(self, number=1000000):
        names = self._names
        if callable(self._setup):
            self._setup()
        else:
            exec(self._setup, names)
        action = self._stmt if callable(self._stmt) else None
        if action is None:
            code = self._stmt
            action = lambda: exec(code, names)
        start = self._timer()
        for _ in range(number):
            action()
        return self._timer() - start

    def repeat(self, repeat=5, number=1000000):
        return [self.timeit(number) for _ in range(repeat)]

    def autorange(self, callback=None):
        number = 1
        while True:
            for one in (number, number * 2, number * 5):
                taken = self.timeit(one)
                if callback:
                    callback(one, taken)
                if taken >= 0.2:
                    return one, taken
            number *= 10


def timeit(stmt='pass', setup='pass', timer=default_timer, number=1000000, globals=None):
    return Timer(stmt, setup, timer, globals).timeit(number)


def _main():
    import argparse
    parser = argparse.ArgumentParser(prog='timeit', description=__doc__)
    parser.add_argument('-n', '--number', type=int, help='how often to run it each time')
    parser.add_argument('-r', '--repeat', type=int, default=5, help='how many times to measure')
    parser.add_argument('-s', '--setup', action='append', help='what to run once before that')
    parser.add_argument('statement', nargs='*', default=['pass'])
    given = parser.parse_args()
    timer = Timer('\n'.join(given.statement), '\n'.join(given.setup or ['pass']))
    number = given.number or timer.autorange()[0]
    best = min(timer.repeat(given.repeat, number)) / number
    for unit, size in (('sec', 1), ('msec', 1e-3), ('usec', 1e-6), ('nsec', 1e-9)):
        if best >= size or unit == 'nsec':
            break
    print(f'{number} loop{"s" * (number != 1)}, best of {given.repeat}: {best / size:.3g} {unit} per loop')


def repeat(stmt='pass', setup='pass', timer=default_timer, repeat=5, number=1000000, globals=None):
    return Timer(stmt, setup, timer, globals).repeat(repeat, number)


if __name__ == '__main__':
    _main()

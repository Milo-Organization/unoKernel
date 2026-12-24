class _Named(tuple):
    _names = ()

    def __getattr__(self, name):
        if name in self._names:
            return self[self._names.index(name)]
        raise AttributeError(f"'{type(self).__name__}' object has no attribute '{name}'")

    def __repr__(self):
        parts = ', '.join(f'{name}={value!r}' for name, value in zip(self._names, self))
        return f'sys.{type(self).__name__}({parts})'


class version_info(_Named):
    _names = ('major', 'minor', 'micro', 'releaselevel', 'serial')


class float_info(_Named):
    _names = ('max', 'max_exp', 'max_10_exp', 'min', 'min_exp', 'min_10_exp', 'dig',
              'mant_dig', 'epsilon', 'radix', 'rounds')


class implementation:
    name = 'uno'


version_info = version_info((3, 15, 0, 'final', 0))
float_info = float_info((1.7976931348623157e+308, 1024, 308, 2.2250738585072014e-308, -1021,
                         -307, 15, 53, 2.220446049250313e-16, 2, 1))
implementation.version = version_info

"""Classes that only say what others have to do."""


def abstractmethod(function):
    function.__isabstractmethod__ = True
    return function


def _missing(cls):
    names = []
    for name in dir(cls):
        value = getattr(cls, name, None)
        if isinstance(value, property):
            value = value.fget
        if getattr(value, '__isabstractmethod__', False):
            names.append(name)
    return names


class ABCMeta(type):
    def __new__(meta, name, bases, fields, /, **options):
        cls = super().__new__(meta, name, bases, fields, **options)
        cls.__abstractmethods__ = frozenset(_missing(cls))
        cls._registered = []
        return cls

    def __call__(cls, *arguments, **named):
        missing = cls.__abstractmethods__
        if missing:
            names = ', '.join(f"'{name}'" for name in sorted(missing))
            plural = '' if len(missing) == 1 else 's'
            raise TypeError(f"Can't instantiate abstract class {cls.__name__} "
                            f"without an implementation for abstract method{plural} {names}")
        return super().__call__(*arguments, **named)

    def register(cls, other):
        cls._registered.append(other)
        return other

    def __instancecheck__(cls, value):
        return cls.__subclasscheck__(type(value))

    def __subclasscheck__(cls, other):
        if cls in other.__mro__:
            return True
        hook = getattr(cls, '__subclasshook__', None)
        if hook is not None:
            answer = hook(other)
            if answer is not NotImplemented:
                return answer
        if any(issubclass(other, own) for own in cls._registered):
            return True
        return False


class ABC(metaclass=ABCMeta):
    pass

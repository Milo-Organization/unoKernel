"""Names for types. Nothing here checks anything while a program runs."""

import collections as _collections
import collections.abc as _abc
from functools import wraps as _wraps


class _Special:
    """Takes types in brackets, and stays what it is."""

    def __init__(self, name, origin=None):
        self._name = name
        self.__origin__ = origin
        self.__args__ = ()

    def __getitem__(self, item):
        one = _Special(self._name, self.__origin__)
        one.__args__ = item if isinstance(item, tuple) else (item,)
        return one

    def __call__(self, *arguments, **named):
        if self.__origin__ is None:
            raise TypeError(f'Cannot instantiate {self!r}')
        return self.__origin__(*arguments, **named)

    def __instancecheck__(self, value):
        if self._name in ('Union', 'Optional'):
            kinds = tuple([type(None) if one is None else one for one in self.__args__])
            return isinstance(value, kinds) or self._name == 'Optional' and value is None
        if self.__origin__ is None:
            raise TypeError(f'{self!r} cannot be used with isinstance()')
        return isinstance(value, self.__origin__)

    def __or__(self, other):
        return Union[self, other]

    __ror__ = __or__

    def __repr__(self):
        def show(one):
            if isinstance(one, type):
                return one.__name__ if one.__module__ == 'builtins' else f'{one.__module__}.{one.__name__}'
            return '...' if one is ... else repr(one)
        inside = f"[{', '.join([show(one) for one in self.__args__])}]" if self.__args__ else ''
        return f'typing.{self._name}{inside}'

    def __eq__(self, other):
        return isinstance(other, _Special) and (self._name, self.__args__) == (other._name, other.__args__)

    def __hash__(self):
        return hash((self._name, self.__args__))


for _name in ('Any Union Optional Literal Final ClassVar Annotated Concatenate TypeGuard TypeIs NoReturn '
              'Never Self LiteralString Unpack Required NotRequired ReadOnly TypeAlias').split():
    globals()[_name] = _Special(_name)
for _name, _origin in dict(
        List=list, Dict=dict, Set=set, FrozenSet=frozenset, Tuple=tuple, Type=type,
        Deque=_collections.deque, DefaultDict=_collections.defaultdict, Counter=_collections.Counter,
        OrderedDict=_collections.OrderedDict, ChainMap=_collections.ChainMap, Text=str,
        Hashable=_abc.Hashable, Iterable=_abc.Iterable, Iterator=_abc.Iterator,
        Generator=_abc.Generator, Reversible=_abc.Reversible, Sized=_abc.Sized,
        Container=_abc.Container, Collection=_abc.Collection, Sequence=_abc.Sequence,
        MutableSequence=_abc.MutableSequence, AbstractSet=_abc.Set, MutableSet=_abc.MutableSet,
        Mapping=_abc.Mapping, MutableMapping=_abc.MutableMapping).items():
    globals()[_name] = _Special(_name, _origin)
Callable = _Special('Callable', _abc.Callable)
Pattern, Match = _Special('Pattern'), _Special('Match')
IO, TextIO, BinaryIO = _Special('IO'), _Special('TextIO'), _Special('BinaryIO')
Text = str
AnyStr = 'AnyStr'
TYPE_CHECKING = False


class TypeVar:
    def __init__(self, name, *constraints, bound=None, covariant=False, contravariant=False, **named):
        self.__name__ = name
        self.__bound__ = bound
        self.__constraints__ = constraints

    def __repr__(self):
        return f'~{self.__name__}'

    def __or__(self, other):
        return Union[self, other]

    __ror__ = __or__


class ParamSpec(TypeVar):
    args = kwargs = None


class TypeVarTuple(TypeVar):
    def __iter__(self):
        yield self


class Generic:
    def __class_getitem__(cls, item):
        return cls


class Protocol(Generic):
    pass


def runtime_checkable(cls):
    names = [name for name in cls.__dict__ if not name.startswith('_') or name.startswith('__')
             and name in ('__len__', '__iter__', '__call__', '__getitem__', '__contains__', '__enter__', '__exit__')]
    names += [name for name in cls.__dict__.get('__annotations__', {})]
    cls.__instancecheck__ = None

    class Checked(type):
        def __instancecheck__(self, value):
            return all(hasattr(value, name) for name in names)
    return Checked(cls.__name__, (cls,), {})


def cast(typ, val):
    return val


def overload(function):
    def no_function(*arguments, **named):
        raise NotImplementedError('You should not call an overloaded function.')
    return no_function


def final(one):
    return one


override = no_type_check = final


def NewType(name, tp):
    function = lambda value: value
    function.__name__ = function.__qualname__ = name
    function.__supertype__ = tp
    return function


def get_type_hints(obj, globalns=None, localns=None, include_extras=False):
    import sys
    all = {}
    for cls in reversed(getattr(obj, '__mro__', (obj,))):
        module = sys.modules.get(getattr(cls, '__module__', None))
        names = globalns or (module.__dict__ if module else {})
        for name, one in getattr(cls, '__dict__', {}).get('__annotations__', {}).items():
            all[name] = eval(one, names, localns) if isinstance(one, str) else one
    return all


def get_origin(tp):
    return getattr(tp, '__origin__', None)


def get_args(tp):
    return getattr(tp, '__args__', ())


def assert_never(value):
    raise AssertionError(f'Expected code to be unreachable, but got: {value!r}')


def assert_type(value, typ):
    return value


def reveal_type(value):
    print(f'Runtime type is {type(value).__name__!r}')
    return value


class _NamedTupleMeta(type):
    def __new__(meta, name, bases, fields):
        if not bases:
            return super().__new__(meta, name, bases, fields)
        names = list(fields.get('__annotations__', {}))
        defaults = []
        for one in names:
            if one in fields:
                defaults.append(fields[one])
            elif defaults:
                raise TypeError(f'Non-default namedtuple field {one} cannot follow default field')
        cls = _collections.namedtuple(name, names, defaults=defaults)
        for key, value in fields.items():
            if key not in names and key not in ('__qualname__', '__module__', '__classcell__', '__doc__'):
                setattr(cls, key, value)
        if fields.get('__doc__'):
            cls.__doc__ = fields['__doc__']
        return cls

    def __call__(cls, typename, fields=(), /, **named):
        fields = list(fields) or list(named.items())
        return _collections.namedtuple(typename, [one[0] for one in fields])


class NamedTuple(metaclass=_NamedTupleMeta):
    pass


class _TypedDictMeta(type):
    def __new__(meta, name, bases, fields, total=True, **options):
        return super().__new__(meta, name, (dict,) if not bases or bases == (TypedDict,) else bases, {
            key: value for key, value in fields.items() if key.startswith('__')})

    def __call__(cls, *arguments, **named):
        return dict(*arguments, **named)


TypedDict = None
TypedDict = type.__new__(_TypedDictMeta, 'TypedDict', (dict,), {})

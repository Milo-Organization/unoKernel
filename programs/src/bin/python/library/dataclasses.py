"""Classes that mostly hold values."""

import sys as _sys


class _Missing:
    def __repr__(self):
        return '<dataclasses._MISSING_TYPE object>'


MISSING = _Missing()


class KW_ONLY:
    pass


class FrozenInstanceError(AttributeError):
    pass


class Field:
    def __init__(self, default, default_factory, init, repr, hash, compare, metadata, kw_only):
        self.name = None
        self.type = None
        self.default = default
        self.default_factory = default_factory
        self.init = init
        self.repr = repr
        self.hash = hash
        self.compare = compare
        self.metadata = metadata or {}
        self.kw_only = kw_only
        self.is_init_only = False


def field(*, default=MISSING, default_factory=MISSING, init=True, repr=True, hash=None,
          compare=True, metadata=None, kw_only=MISSING):
    if default is not MISSING and default_factory is not MISSING:
        raise ValueError('cannot specify both default and default_factory')
    return Field(default, default_factory, init, repr, hash, compare, metadata, kw_only)


def _is(annotation, name):
    # Annotations are texts here.
    return annotation.split('[')[0].split('.')[-1].strip('\'" ') == name


def _collect(cls, kw_only):
    fields = {}
    for base in reversed(cls.__mro__[1:]):
        if '__dataclass_fields__' in base.__dict__:
            fields.update(base.__dict__['__dataclass_fields__'])
    for name, annotation in cls.__dict__.get('__annotations__', {}).items():
        if _is(annotation, 'ClassVar'):
            continue
        if _is(annotation, 'KW_ONLY'):
            kw_only = True
            continue
        default = cls.__dict__.get(name, MISSING)
        one = default if isinstance(default, Field) else field(default=default)
        if isinstance(one.default, (list, dict, set)):
            raise ValueError(f'mutable default {type(one.default)} for field {name} is not allowed: '
                             'use default_factory')
        if isinstance(default, Field):
            if one.default is MISSING:
                delattr(cls, name)
            else:
                setattr(cls, name, one.default)
        one.name = name
        one.type = annotation
        one.is_init_only = _is(annotation, 'InitVar')
        if one.kw_only is MISSING:
            one.kw_only = kw_only
        fields[name] = one
    return fields


def dataclass(cls=None, /, *, init=True, repr=True, eq=True, order=False, unsafe_hash=False,
              frozen=False, match_args=True, kw_only=False, slots=False, weakref_slot=False):
    def wrap(cls):
        return _process(cls, init, repr, eq, order, unsafe_hash, frozen, match_args, kw_only)
    return wrap if cls is None else wrap(cls)


def _process(cls, init, repr, eq, order, unsafe_hash, frozen, match_args, kw_only):
    fields = _collect(cls, kw_only)
    cls.__dataclass_fields__ = fields
    cls.__dataclass_params__ = {'frozen': frozen, 'eq': eq, 'order': order}
    known = [one for one in fields.values() if not one.is_init_only]
    name_of_class = cls.__qualname__

    def add(function, name=None):
        function.__name__ = name or function.__name__
        function.__qualname__ = f'{name_of_class}.{function.__name__}'
        if function.__name__ not in cls.__dict__:
            setattr(cls, function.__name__, function)

    if init:
        _add_init(cls, fields, frozen)
    if repr:
        shown = [one.name for one in known if one.repr]

        def __repr__(self):
            parts = [f'{name}={getattr(self, name)!r}' for name in shown]
            return f"{type(self).__qualname__}({', '.join(parts)})"
        add(__repr__)
    compared = [one.name for one in known if one.compare]

    def values(self):
        return tuple([getattr(self, name) for name in compared])
    if eq:
        def __eq__(self, other):
            if type(other) is not type(self):
                return NotImplemented
            return values(self) == values(other)
        add(__eq__)
    if order:
        if not eq:
            raise ValueError('eq must be true if order is true')

        def make(compare):
            def method(self, other):
                if type(other) is not type(self):
                    return NotImplemented
                return compare(values(self), values(other))
            return method
        add(make(lambda a, b: a < b), '__lt__')
        add(make(lambda a, b: a <= b), '__le__')
        add(make(lambda a, b: a > b), '__gt__')
        add(make(lambda a, b: a >= b), '__ge__')
    if unsafe_hash or eq and frozen:
        hashed = [one.name for one in known if (one.compare if one.hash is None else one.hash)]

        def __hash__(self):
            return hash(tuple([getattr(self, name) for name in hashed]))
        if cls.__dict__.get('__hash__') is None:
            cls.__hash__ = __hash__
    elif eq and '__hash__' not in cls.__dict__:
        cls.__hash__ = None
    if frozen:
        def __setattr__(self, name, value):
            if type(self) is cls or name in fields:
                raise FrozenInstanceError(f'cannot assign to field {name!r}')
            super(cls, self).__setattr__(name, value)

        def __delattr__(self, name):
            if type(self) is cls or name in fields:
                raise FrozenInstanceError(f'cannot delete field {name!r}')
            super(cls, self).__delattr__(name)
        cls.__setattr__ = __setattr__
        cls.__delattr__ = __delattr__
    if match_args and '__match_args__' not in cls.__dict__:
        cls.__match_args__ = tuple([one.name for one in fields.values() if one.init and not one.kw_only])
    return cls


def _add_init(cls, fields, frozen):
    """Writes the function as text, so that wrong arguments give the usual messages."""
    names = {'_missing': MISSING, '_set': object.__setattr__}
    given, named, body = [], [], []
    has_default = False
    after = []
    for place, one in enumerate(fields.values()):
        if not one.init:
            if one.default_factory is not MISSING:
                names[f'_factory{place}'] = one.default_factory
                value = f'_factory{place}()'
            else:
                continue
        else:
            text = one.name
            value = one.name
            if one.default is not MISSING:
                names[f'_default{place}'] = one.default
                text += f'=_default{place}'
            elif one.default_factory is not MISSING:
                names[f'_factory{place}'] = one.default_factory
                text += '=_missing'
                value = f'_factory{place}() if {one.name} is _missing else {one.name}'
            elif not one.kw_only and has_default:
                raise TypeError(f'non-default argument {one.name!r} follows default argument')
            has_default = has_default or not one.kw_only and '=' in text
            (named if one.kw_only else given).append(text)
        if one.is_init_only:
            after.append(one.name)
        elif frozen:
            body.append(f'_set(_self, {one.name!r}, {value})')
        else:
            body.append(f'_self.{one.name} = {value}')
    if hasattr(cls, '__post_init__'):
        body.append(f"_self.__post_init__({', '.join(after)})")
    arguments = ', '.join(['_self', *given] + (['*', *named] if named else []))
    lines = '\n    '.join(body or ['pass'])
    exec(f'def __init__({arguments}):\n    {lines}\n', names)
    init = names['__init__']
    init.__qualname__ = f'{cls.__qualname__}.__init__'
    if '__init__' not in cls.__dict__:
        cls.__init__ = init


class InitVar:
    def __class_getitem__(cls, item):
        return cls


def is_dataclass(obj):
    return hasattr(obj if isinstance(obj, type) else type(obj), '__dataclass_fields__')


def fields(class_or_instance):
    try:
        all = class_or_instance.__dataclass_fields__
    except AttributeError:
        raise TypeError('must be called with a dataclass type or instance') from None
    return tuple([one for one in all.values() if not one.is_init_only])


def asdict(obj, *, dict_factory=dict):
    if isinstance(obj, type) or not is_dataclass(obj):
        raise TypeError('asdict() should be called on dataclass instances')

    def go(value):
        if is_dataclass(value) and not isinstance(value, type):
            return dict_factory([(one.name, go(getattr(value, one.name))) for one in fields(value)])
        return _inside(value, go)
    return go(obj)


def astuple(obj, *, tuple_factory=tuple):
    if isinstance(obj, type) or not is_dataclass(obj):
        raise TypeError('astuple() should be called on dataclass instances')

    def go(value):
        if is_dataclass(value) and not isinstance(value, type):
            return tuple_factory([go(getattr(value, one.name)) for one in fields(value)])
        return _inside(value, go)
    return go(obj)


def _inside(value, go):
    if isinstance(value, tuple) and hasattr(value, '_fields'):
        return type(value)(*[go(one) for one in value])
    if isinstance(value, (list, tuple, set, frozenset)):
        return type(value)([go(one) for one in value])
    if isinstance(value, dict):
        return type(value)((go(key), go(one)) for key, one in value.items())
    return value


def replace(obj, /, **changes):
    if isinstance(obj, type) or not is_dataclass(obj):
        raise TypeError('replace() should be called on dataclass instances')
    for one in obj.__dataclass_fields__.values():
        if not one.init:
            if one.name in changes:
                raise TypeError(f'field {one.name} is declared with init=False, '
                                'it cannot be specified with replace()')
        elif one.name not in changes and not one.is_init_only:
            changes[one.name] = getattr(obj, one.name)
    return type(obj)(**changes)


def make_dataclass(cls_name, fields, *, bases=(), namespace=None, **options):
    space = dict(namespace or {})
    annotations = {}
    for one in fields:
        if isinstance(one, str):
            one = (one, 'Any')
        annotations[one[0]] = one[1] if isinstance(one[1], str) else getattr(one[1], '__name__', 'Any')
        if len(one) == 3:
            space[one[0]] = one[2]
    space['__annotations__'] = annotations
    return dataclass(type(cls_name, bases, space), **options)

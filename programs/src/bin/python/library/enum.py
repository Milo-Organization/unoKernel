"""Names for a fixed set of values."""


class auto:
    def __init__(self, value=None):
        self.value = value


class nonmember:
    def __init__(self, value):
        self.value = value


class member(nonmember):
    pass


class _Names(dict):
    def __init__(self, cls_name):
        super().__init__()
        self.members = []
        self.ignored = []
        self.cls_name = cls_name

    def __setitem__(self, name, value):
        is_private = name.startswith(f'_{self.cls_name}__')
        if name == '_ignore_':
            self.ignored = value.replace(',', ' ').split() if isinstance(value, str) else list(value)
        elif isinstance(value, nonmember) and not isinstance(value, member):
            value = value.value
        elif name.startswith('_') and (name.endswith('_') or is_private):
            pass
        elif name in self.ignored:
            pass
        elif name in self.members:
            raise TypeError(f'{name!r} already defined as {self[name]!r}')
        elif isinstance(value, member):
            value = value.value
            self.members.append(name)
        elif not _is_method(value):
            self.members.append(name)
            if isinstance(value, auto):
                last = [self[one] for one in self.members[:-1]]
                make = self.get('_generate_next_value_')
                make = getattr(make, '__func__', make) or self.usual
                value.value = make(name, 1, len(last), last)
                value = value.value
            elif isinstance(value, tuple) and any(isinstance(one, auto) for one in value):
                last = [self[one] for one in self.members[:-1]]
                value = tuple([self.usual(name, 1, len(last), last) if isinstance(one, auto) else one
                               for one in value])
        super().__setitem__(name, value)


def _is_method(value):
    kind = type(value)
    return any('__get__' in one.__dict__ for one in kind.__mro__) or kind.__name__ in (
        'function', 'property', 'classmethod', 'staticmethod')


class EnumType(type):
    @classmethod
    def __prepare__(meta, name, bases, **options):
        names = _Names(name)
        base = next((one for one in bases if isinstance(one, EnumType)), None)
        names.usual = base._generate_next_value_ if base is not None else None
        return names

    def __new__(meta, name, bases, names, *, boundary=None, **options):
        members = {one: names[one] for one in getattr(names, 'members', [])}
        fields = {key: value for key, value in names.items() if key not in members and key != '_ignore_'}
        cls = super().__new__(meta, name, bases, fields)
        cls._member_map_ = {}
        cls._member_names_ = []
        cls._value2member_map_ = {}
        # Something like `int` or `str` that the members also are.
        inner = object
        for one in cls.__mro__[1:]:
            if one in (int, float, str, bytes, tuple, bool):
                inner = one
                break
        cls._member_type_ = inner
        own_new = None
        for one in cls.__mro__:
            if isinstance(one, EnumType) and '__new__' in one.__dict__ and one.__name__ not in _OWN:
                own_new = one.__dict__['__new__']
                break
        own_new = getattr(own_new, '__func__', own_new)
        for key, value in members.items():
            arguments = value if isinstance(value, tuple) else (value,)
            if own_new is not None:
                one = own_new(cls, *arguments)
                if '_value_' not in one.__dict__:
                    one._value_ = value
            elif inner is object:
                one = object.__new__(cls)
                one._value_ = value
            else:
                one = inner.__new__(cls, *(value if inner is not tuple else (value,))) \
                    if isinstance(value, tuple) else inner.__new__(cls, value)
                one._value_ = inner(*arguments) if inner is not tuple else value
            if '__init__' in cls.__dict__ or any(
                    '__init__' in base.__dict__ for base in cls.__mro__
                    if isinstance(base, EnumType) and base.__name__ not in _OWN):
                one.__init__(*arguments)
            known = cls._find(one._value_)
            if known is not None:
                # Another name for the same value.
                cls._member_map_[key] = known
                type.__setattr__(cls, key, known)
                continue
            one._name_ = key
            one._sort_order_ = len(cls._member_names_)
            cls._member_map_[key] = one
            type.__setattr__(cls, key, one)
            is_whole = isinstance(one._value_, int) and issubclass(cls, Flag)
            if not is_whole or one._value_ and one._value_ & one._value_ - 1 == 0:
                cls._member_names_.append(key)
            try:
                cls._value2member_map_[one._value_] = one
            except TypeError:
                pass
        return cls

    def _find(cls, value):
        try:
            return cls._value2member_map_.get(value)
        except TypeError:
            for one in cls._member_map_.values():
                if one._value_ == value:
                    return one

    def __call__(cls, value, names=None, *more, module=None, start=1, type=None, **options):
        if names is not None:
            return cls._make(value, names, start, type)
        if more:
            value = (value, names, *more)
        found = value if isinstance(value, cls) else cls._find(value)
        if found is None:
            found = cls._missing_(value)
        if found is None:
            raise ValueError(f'{value!r} is not a valid {cls.__qualname__}')
        return found

    def _make(cls, name, names, start, kind):
        if isinstance(names, str):
            names = names.replace(',', ' ').split()
        if isinstance(names, dict):
            names = list(names.items())
        bases = (cls,) if kind is None else (kind, cls)
        space = EnumType.__prepare__(name, bases)
        values = []
        for place, one in enumerate(names):
            if isinstance(one, str):
                one = (one, cls._generate_next_value_(one, start, place, values))
            values.append(one[1])
            space[one[0]] = one[1]
        return EnumType.__new__(EnumType, name, bases, space)

    def __iter__(cls):
        return iter([cls._member_map_[name] for name in cls._member_names_])

    def __reversed__(cls):
        return reversed([cls._member_map_[name] for name in cls._member_names_])

    def __len__(cls):
        return len(cls._member_names_)

    def __bool__(cls):
        return True

    def __getitem__(cls, name):
        return cls._member_map_[name]

    def __contains__(cls, value):
        return isinstance(value, cls) or cls._find(value) is not None

    def __setattr__(cls, name, value):
        if name in cls.__dict__.get('_member_map_', {}):
            raise AttributeError(f'cannot reassign member {name!r}')
        super().__setattr__(name, value)

    @property
    def __members__(cls):
        return dict(cls._member_map_)

    def __repr__(cls):
        kind = 'flag' if 'Flag' in globals() and issubclass(cls, Flag) else 'enum'
        return f'<{kind} {cls.__name__!r}>'


EnumMeta = EnumType
_OWN = {'Enum', 'IntEnum', 'StrEnum', 'Flag', 'IntFlag', 'ReprEnum'}


class Enum(metaclass=EnumType):
    @staticmethod
    def _generate_next_value_(name, start, count, last_values):
        numbers = [one for one in last_values if isinstance(one, (int, float))]
        return max(numbers) + 1 if numbers else start

    @classmethod
    def _missing_(cls, value):
        return None

    @property
    def name(self):
        return self._name_

    @property
    def value(self):
        return self._value_

    def __repr__(self):
        return f'<{type(self).__name__}.{self._name_}: {self._value_!r}>'

    def __str__(self):
        return f'{type(self).__name__}.{self._name_}'

    def __format__(self, spec):
        return format(str(self), spec)

    def __hash__(self):
        return hash(self._name_)

    def __eq__(self, other):
        if type(self)._member_type_ is object:
            return self is other
        return type(self)._member_type_(self) == other

    def __copy__(self):
        return self

    def __deepcopy__(self, memo):
        return self


class ReprEnum(Enum):
    pass


class IntEnum(int, ReprEnum):
    def __str__(self):
        return str(self._value_)

    def __repr__(self):
        return Enum.__repr__(self)

    def __format__(self, spec):
        return format(self._value_, spec)

    def __hash__(self):
        return hash(self._value_)


class StrEnum(str, ReprEnum):
    @staticmethod
    def _generate_next_value_(name, start, count, last_values):
        return name.lower()

    def __str__(self):
        return self._value_

    def __repr__(self):
        return Enum.__repr__(self)

    def __format__(self, spec):
        return format(self._value_, spec)

    def __hash__(self):
        return hash(self._value_)


class Flag(Enum):
    @staticmethod
    def _generate_next_value_(name, start, count, last_values):
        last = max([one for one in last_values if isinstance(one, int)], default=0)
        return start if last == 0 else 1 << last.bit_length()

    @classmethod
    def _missing_(cls, value):
        if not isinstance(value, int):
            return None
        every = 0
        for one in cls._member_map_.values():
            every |= one._value_
        if value < 0:
            value &= every
            known = cls._find(value)
            if known is not None:
                return known
        elif value & ~every and not issubclass(cls, int):
            raise ValueError(f'{cls!r} invalid value {value!r}')
        inner = cls._member_type_
        one = object.__new__(cls) if inner is object else inner.__new__(cls, value)
        one._value_ = value
        names = [name for name in cls._member_names_ if cls._member_map_[name]._value_ & value]
        one._name_ = '|'.join(names) or None
        cls._value2member_map_[value] = one
        return one

    def _other(self, other):
        if isinstance(other, type(self)):
            return other._value_
        if type(self)._member_type_ is int and isinstance(other, int):
            return other
        return None

    def __or__(self, other):
        other = self._other(other)
        return NotImplemented if other is None else type(self)(self._value_ | other)

    def __and__(self, other):
        other = self._other(other)
        return NotImplemented if other is None else type(self)(self._value_ & other)

    def __xor__(self, other):
        other = self._other(other)
        return NotImplemented if other is None else type(self)(self._value_ ^ other)

    __ror__, __rand__, __rxor__ = __or__, __and__, __xor__

    def __invert__(self):
        return type(self)(~self._value_)

    def __contains__(self, other):
        return other._value_ & self._value_ == other._value_

    def __bool__(self):
        return bool(self._value_)

    def __iter__(self):
        return iter([one for one in type(self) if one._value_ & self._value_])

    def __len__(self):
        return bin(self._value_).count('1')

    def __repr__(self):
        name = type(self).__name__
        if self._name_ is None:
            return f'<{name}: {self._value_!r}>'
        return f'<{name}.{self._name_}: {self._value_!r}>'

    def __str__(self):
        if self._name_ is None:
            return f'{type(self).__name__}({self._value_!r})'
        return f'{type(self).__name__}.{self._name_}'


class IntFlag(int, ReprEnum, Flag):
    def __str__(self):
        return str(self._value_)

    def __format__(self, spec):
        return format(self._value_, spec)

    def __hash__(self):
        return hash(self._value_)

    __repr__ = Flag.__repr__
    __or__, __and__, __xor__ = Flag.__or__, Flag.__and__, Flag.__xor__
    __ror__, __rand__, __rxor__ = Flag.__or__, Flag.__and__, Flag.__xor__
    __invert__ = Flag.__invert__


def unique(enumeration):
    doubles = [f'{name} -> {one._name_}' for name, one in enumeration.__members__.items()
               if name != one._name_]
    if doubles:
        raise ValueError(f"duplicate values found in {enumeration!r}: {', '.join(doubles)}")
    return enumeration

"""Classes that have no name of their own in the language."""

FunctionType = LambdaType = type(lambda: None)
BuiltinFunctionType = BuiltinMethodType = type(len)
GeneratorType = type((lambda: (yield))())
NoneType = type(None)
NotImplementedType = type(NotImplemented)
EllipsisType = type(...)


class _Own:
    def method(self):
        pass


MethodType = type(_Own().method)
import sys as _sys
ModuleType = type(_sys)
GenericAlias = UnionType = type


class SimpleNamespace:
    def __init__(self, mapping=(), /, **named):
        self.__dict__.update(mapping, **named)

    def __eq__(self, other):
        return isinstance(other, SimpleNamespace) and self.__dict__ == other.__dict__

    def __repr__(self):
        parts = ', '.join([f'{name}={value!r}' for name, value in self.__dict__.items()])
        name = 'namespace' if type(self) is SimpleNamespace else type(self).__name__
        return f'{name}({parts})'


class MappingProxyType:
    def __init__(self, mapping):
        self._mapping = mapping

    def __getitem__(self, key): return self._mapping[key]
    def __iter__(self): return iter(self._mapping)
    def __len__(self): return len(self._mapping)
    def __contains__(self, key): return key in self._mapping
    def __eq__(self, other): return self._mapping == other
    def __repr__(self): return f'mappingproxy({self._mapping!r})'
    def __getattr__(self, name): return getattr(self._mapping, name)


class DynamicClassAttribute(property):
    pass


def new_class(name, bases=(), kwds=None, exec_body=None):
    space = {}
    if exec_body is not None:
        exec_body(space)
    named = dict(kwds or {})
    return named.pop('metaclass', type)(name, tuple(bases), space, **named)


def coroutine(function):
    return function

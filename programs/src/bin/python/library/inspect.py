"""Says what things are."""

import types as _types


def isclass(object): return isinstance(object, type)
def isfunction(object): return isinstance(object, _types.FunctionType)
def ismethod(object): return isinstance(object, _types.MethodType)
def isbuiltin(object): return isinstance(object, _types.BuiltinFunctionType)
def ismodule(object): return isinstance(object, _types.ModuleType)
def isgenerator(object): return isinstance(object, _types.GeneratorType)
def isroutine(object): return isfunction(object) or ismethod(object) or isbuiltin(object)
def isabstract(object): return bool(getattr(object, '__abstractmethods__', ()))


def getmembers(object, predicate=None):
    result = []
    for name in dir(object):
        value = getattr(object, name, None)
        if predicate is None or predicate(value):
            result.append((name, value))
    return result


def getdoc(object):
    text = getattr(object, '__doc__', None)
    return None if text is None else cleandoc(text)


def cleandoc(doc):
    from textwrap import dedent
    first, _, rest = doc.expandtabs().partition('\n')
    return (first.lstrip() + ('\n' + dedent(rest) if rest else '')).strip('\n').rstrip()


def getmodule(object):
    import sys
    return sys.modules.get(getattr(object, '__module__', None))


def getmro(cls):
    return cls.__mro__

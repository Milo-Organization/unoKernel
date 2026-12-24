"""The signs of the language as functions."""


def lt(a, b): return a < b
def le(a, b): return a <= b
def eq(a, b): return a == b
def ne(a, b): return a != b
def ge(a, b): return a >= b
def gt(a, b): return a > b
def not_(a): return not a
def truth(a): return bool(a)
def is_(a, b): return a is b
def is_not(a, b): return a is not b
def add(a, b): return a + b
def sub(a, b): return a - b
def mul(a, b): return a * b
def matmul(a, b): return a @ b
def truediv(a, b): return a / b
def floordiv(a, b): return a // b
def mod(a, b): return a % b
def pow(a, b): return a ** b
def and_(a, b): return a & b
def or_(a, b): return a | b
def xor(a, b): return a ^ b
def lshift(a, b): return a << b
def rshift(a, b): return a >> b
def neg(a): return -a
def pos(a): return +a
def inv(a): return ~a
def concat(a, b): return a + b
def contains(a, b): return b in a
def getitem(a, b): return a[b]
def countOf(a, b): return sum(1 for one in a if one is b or one == b)


invert = inv
abs = abs


def index(a):
    return a.__index__()


def setitem(a, b, c):
    a[b] = c


def delitem(a, b):
    del a[b]


def indexOf(a, b):
    for place, one in enumerate(a):
        if one is b or one == b:
            return place
    raise ValueError('sequence.index(x): x not in sequence')


def iadd(a, b):
    a += b
    return a


def imul(a, b):
    a *= b
    return a


def length_hint(value, default=0):
    try:
        return len(value)
    except TypeError:
        return default


def itemgetter(item, /, *items):
    if not items:
        return lambda value: value[item]
    items = (item,) + items
    return lambda value: tuple([value[one] for one in items])


def attrgetter(name, /, *names):
    def get(value, name):
        for part in name.split('.'):
            value = getattr(value, part)
        return value
    if not names:
        return lambda value: get(value, name)
    names = (name,) + names
    return lambda value: tuple([get(value, one) for one in names])


def methodcaller(name, /, *arguments, **named):
    return lambda value: getattr(value, name)(*arguments, **named)

"""References. Here they keep things alive, because nothing tells when a thing goes."""


class ref:
    def __init__(self, object, callback=None):
        self._object = object

    def __call__(self):
        return self._object

    def __eq__(self, other):
        return isinstance(other, ref) and self._object == other._object

    def __hash__(self):
        return hash(self._object)


ReferenceType = WeakMethod = ref


def proxy(object, callback=None):
    return object


class WeakValueDictionary(dict):
    pass


class WeakKeyDictionary(dict):
    pass


class WeakSet(set):
    pass


class finalize:
    def __init__(self, obj, func, /, *args, **kwargs):
        self._action = func, args, kwargs
        self.alive = True

    def __call__(self, _=None):
        if self.alive:
            self.alive = False
            function, arguments, named = self._action
            return function(*arguments, **named)

    def detach(self):
        self.alive = False

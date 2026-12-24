"""Checksums that only those can make who have the key."""

import hashlib as _hashlib


def _new(digestmod):
    if callable(digestmod):
        return digestmod()
    return _hashlib.new(digestmod if isinstance(digestmod, str) else digestmod.__name__)


class HMAC:
    def __init__(self, key, msg=None, digestmod=''):
        if not digestmod:
            raise TypeError("Missing required argument 'digestmod'.")
        inner, outer = _new(digestmod), _new(digestmod)
        if len(key) > inner.block_size:
            one = _new(digestmod)
            one.update(key)
            key = one.digest()
        key = key.ljust(inner.block_size, b'\0')
        inner.update(bytes([one ^ 0x36 for one in key]))
        outer.update(bytes([one ^ 0x5C for one in key]))
        self._inner, self._outer = inner, outer
        self.digest_size, self.block_size = inner.digest_size, inner.block_size
        self.name = f'hmac-{inner.name}'
        if msg is not None:
            self.update(msg)

    def update(self, msg):
        self._inner.update(msg)

    def digest(self):
        outer = self._outer.copy()
        outer.update(self._inner.digest())
        return outer.digest()

    def hexdigest(self):
        return self.digest().hex()


def new(key, msg=None, digestmod=''):
    return HMAC(key, msg, digestmod)


def digest(key, msg, digest):
    return HMAC(key, msg, digest).digest()


def compare_digest(a, b):
    if isinstance(a, str):
        a, b = a.encode('ascii'), b.encode('ascii')
    different = len(a) != len(b)
    for one, two in zip(a, b):
        different |= one ^ two
    return not different

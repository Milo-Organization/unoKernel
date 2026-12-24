"""Things that nobody can guess."""

import base64 as _base64
from hmac import compare_digest
from random import SystemRandom

_own = SystemRandom()
randbits = _own.getrandbits
choice = _own.choice


def randbelow(exclusive_upper_bound):
    if exclusive_upper_bound <= 0:
        raise ValueError('Upper bound must be positive.')
    return _own._below(exclusive_upper_bound)


def token_bytes(nbytes=None):
    import _random
    return _random.secret(32 if nbytes is None else nbytes)


def token_hex(nbytes=None):
    return token_bytes(nbytes).hex()


def token_urlsafe(nbytes=None):
    return _base64.urlsafe_b64encode(token_bytes(nbytes)).rstrip(b'=').decode()

"""Bytes as letters that every program can send."""

import binascii as _binascii


def _bytes(s):
    if isinstance(s, str):
        try:
            return s.encode('ascii')
        except UnicodeEncodeError:
            raise ValueError('string argument should contain only ASCII characters') from None
    return s


def b64encode(s, altchars=None):
    if isinstance(s, str):
        raise TypeError("a bytes-like object is required, not 'str'")
    text = _binascii.b2a_base64(s, newline=False)
    return text if altchars is None else text.translate(bytes.maketrans(b'+/', altchars))


def b64decode(s, altchars=None, validate=False):
    s = _bytes(s)
    if altchars is not None:
        s = s.translate(bytes.maketrans(_bytes(altchars), b'+/'))
    if validate:
        import re
        if not re.fullmatch(b'[A-Za-z0-9+/]*={0,2}', s):
            raise _binascii.Error('Only base64 data is allowed')
    return _binascii.a2b_base64(s)


def urlsafe_b64encode(s):
    return b64encode(s, b'-_')


def urlsafe_b64decode(s):
    return b64decode(s, b'-_')


standard_b64encode, standard_b64decode, encodebytes = b64encode, b64decode, _binascii.b2a_base64
decodebytes = b64decode
_LETTERS32 = b'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'


def b32encode(s):
    count = len(s)
    s = s + bytes(-count % 5)
    result = b''
    for at in range(0, len(s), 5):
        all = int.from_bytes(s[at:at + 5], 'big')
        result += bytes([_LETTERS32[all >> shift & 31] for shift in range(35, -1, -5)])
    fills = {0: 0, 1: 6, 2: 4, 3: 3, 4: 1}[count % 5]
    return result[:len(result) - fills] + b'=' * fills


def b32decode(s, casefold=False, map01=None):
    s = _bytes(s)
    if len(s) % 8:
        raise _binascii.Error('Incorrect padding')
    if casefold:
        s = s.upper()
    letters = s.rstrip(b'=')
    fills = len(s) - len(letters)
    result = b''
    for at in range(0, len(letters), 8):
        all = 0
        for letter in letters[at:at + 8].ljust(8, b'A'):
            value = _LETTERS32.find(bytes([letter]))
            if value < 0:
                raise _binascii.Error('Non-base32 digit found')
            all = all << 5 | value
        result += all.to_bytes(5, 'big')
    drops = {0: 0, 1: 1, 3: 2, 4: 3, 6: 4}
    if fills not in drops:
        raise _binascii.Error('Incorrect padding')
    return result[:len(result) - drops[fills]]


def b16encode(s):
    return s.hex().upper().encode()


def b16decode(s, casefold=False):
    s = _bytes(s)
    if casefold:
        s = s.upper()
    if s != s.upper():
        raise _binascii.Error('Non-base16 digit found')
    return _binascii.unhexlify(s)

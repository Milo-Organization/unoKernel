"""Bytes as letters."""

import _data

_LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
_VALUES = {letter: value for value, letter in enumerate(_LETTERS)}


class Error(ValueError):
    pass


def hexlify(data, sep=None, bytes_per_sep=1):
    text = data.hex()
    if sep is not None:
        sep = sep if isinstance(sep, str) else sep.decode()
        size = bytes_per_sep * 2
        text = sep.join([text[max(at, 0):at + size] for at in range(len(text) % size - size if len(text) % size else 0, len(text), size)])
    return text.encode()


b2a_hex = hexlify


def unhexlify(hexstr):
    text = hexstr if isinstance(hexstr, str) else hexstr.decode('latin-1')
    if len(text) % 2:
        raise Error('Odd-length string')
    try:
        return bytes([int(text[at:at + 2], 16) for at in range(0, len(text), 2)])
    except ValueError:
        raise Error('Non-hexadecimal digit found') from None


a2b_hex = unhexlify


def b2a_base64(data, *, newline=True):
    result = []
    for at in range(0, len(data) - 2, 3):
        all = data[at] << 16 | data[at + 1] << 8 | data[at + 2]
        result.append(_LETTERS[all >> 18] + _LETTERS[all >> 12 & 63] + _LETTERS[all >> 6 & 63] + _LETTERS[all & 63])
    rest = len(data) % 3
    if rest == 1:
        all = data[-1] << 16
        result.append(_LETTERS[all >> 18] + _LETTERS[all >> 12 & 63] + '==')
    elif rest == 2:
        all = data[-2] << 16 | data[-1] << 8
        result.append(_LETTERS[all >> 18] + _LETTERS[all >> 12 & 63] + _LETTERS[all >> 6 & 63] + '=')
    return (''.join(result) + ('\n' if newline else '')).encode()


def a2b_base64(data, /, *, strict_mode=False):
    text = data if isinstance(data, str) else data.decode('latin-1')
    values = [_VALUES[letter] for letter in text if letter in _VALUES]
    fills = text.rstrip().count('=')
    if len(values) % 4 == 1:
        raise Error('Invalid base64-encoded string: number of data characters '
                    f'({len(values)}) cannot be 1 more than a multiple of 4')
    if len(values) % 4 and len(values) % 4 + fills < 4:
        raise Error('Incorrect padding')
    result = []
    for at in range(0, len(values), 4):
        part = values[at:at + 4]
        all = 0
        for value in part + [0] * (4 - len(part)):
            all = all << 6 | value
        result += [all >> 16, all >> 8 & 255, all & 255][:len(part) - 1]
    return bytes(result)


def crc32(data, value=0, /):
    return _data.crc32(data, value)

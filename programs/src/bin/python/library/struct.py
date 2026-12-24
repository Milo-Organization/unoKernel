"""Values as bytes, like other programs and devices store them."""

import _data


class error(Exception):
    pass


_SIZES = {'x': 1, 'c': 1, 'b': 1, 'B': 1, '?': 1, 'h': 2, 'H': 2, 'i': 4, 'I': 4, 'l': 4, 'L': 4,
          'q': 8, 'Q': 8, 'f': 4, 'd': 8, 's': 1, 'p': 1, 'n': 8, 'N': 8, 'P': 8, 'e': 2}


def _read(format):
    """Returns the order of bytes, and parts with a count, a letter and room in front."""
    if isinstance(format, bytes):
        format = format.decode()
    order, is_native = 'little', True
    if format[:1] in ('@', '=', '<', '>', '!'):
        order = 'big' if format[0] in '>!' else 'little'
        is_native = format[0] == '@'
        format = format[1:]
    parts = []
    count = ''
    size = 0
    for letter in format:
        if letter.isspace():
            continue
        if letter.isdigit():
            count += letter
            continue
        if letter not in _SIZES:
            raise error('bad char in struct format')
        one = 8 if is_native and letter in 'lL' and False else _SIZES[letter]
        room = -size % one if is_native and letter not in 'sp' else 0
        number = int(count) if count else 1
        parts.append((number, letter, room))
        size += room + number * one
        count = ''
    if count:
        raise error('repeat count given without format specifier')
    return order, parts, size


def calcsize(format, /):
    return _read(format)[2]


def pack(format, /, *values):
    order, parts, _ = _read(format)
    wanted = sum(1 if letter in 'sp' else 0 if letter == 'x' else count for count, letter, _ in parts)
    if wanted != len(values):
        raise error(f'pack expected {wanted} items for packing (got {len(values)})')
    values = iter(values)
    result = []
    for count, letter, room in parts:
        result.append(bytes(room))
        if letter == 'x':
            result.append(bytes(count))
            continue
        if letter in 'sp':
            value = next(values)
            if not isinstance(value, bytes):
                raise error(f"argument for '{letter}' must be a bytes object")
            if letter == 'p':
                value = bytes([min(len(value), count - 1)]) + value[:count - 1]
            result.append(value[:count].ljust(count, b'\0'))
            continue
        size = _SIZES[letter]
        for _ in range(count):
            value = next(values)
            if letter == 'c':
                if not isinstance(value, bytes) or len(value) != 1:
                    raise error('char format requires a bytes object of length 1')
                result.append(value)
            elif letter == '?':
                result.append(b'\1' if value else b'\0')
            elif letter in 'fd':
                if not isinstance(value, (int, float)) and not hasattr(value, '__float__'):
                    raise error('required argument is not a float')
                result.append(_data.float_bits(value, size).to_bytes(size, order))
            else:
                if not hasattr(value, '__index__'):
                    raise error('required argument is not an integer')
                try:
                    result.append(value.__index__().to_bytes(size, order, signed=letter in 'bhilqn'))
                except OverflowError:
                    is_signed = letter in 'bhilqn'
                    low = -(1 << size * 8 - 1) if is_signed else 0
                    high = (1 << size * 8 - is_signed) - 1
                    raise error(f"'{letter}' format requires {low} <= number <= {high}") from None
    return b''.join(result)


def unpack_from(format, /, buffer, offset=0):
    order, parts, size = _read(format)
    if len(buffer) - offset < size:
        raise error(f'unpack_from requires a buffer of at least {size + offset} bytes for unpacking '
                    f'{size} bytes at offset {offset} (actual buffer size is {len(buffer)})')
    at = offset
    result = []
    for count, letter, room in parts:
        at += room
        if letter in 'spx':
            part = buffer[at:at + count]
            at += count
            if letter != 'x':
                result.append(part if letter == 's' else part[1:1 + part[0]])
            continue
        one = _SIZES[letter]
        for _ in range(count):
            part = buffer[at:at + one]
            at += one
            if letter == 'c':
                result.append(part)
            elif letter == '?':
                result.append(part != b'\0')
            elif letter in 'fd':
                result.append(_data.float_from_bits(int.from_bytes(part, order), one))
            else:
                result.append(int.from_bytes(part, order, signed=letter in 'bhilqn'))
    return tuple(result)


def unpack(format, buffer, /):
    size = calcsize(format)
    if len(buffer) != size:
        raise error(f'unpack requires a buffer of {size} bytes')
    return unpack_from(format, buffer)


def iter_unpack(format, buffer, /):
    size = calcsize(format)
    if not size or len(buffer) % size:
        raise error(f'iterative unpacking requires a buffer of a multiple of {size} bytes')
    for at in range(0, len(buffer), size):
        yield unpack_from(format, buffer, at)


class Struct:
    def __init__(self, format):
        self.format = format
        self.size = calcsize(format)

    def pack(self, *values): return pack(self.format, *values)
    def unpack(self, buffer): return unpack(self.format, buffer)
    def unpack_from(self, buffer, offset=0): return unpack_from(self.format, buffer, offset)
    def iter_unpack(self, buffer): return iter_unpack(self.format, buffer)

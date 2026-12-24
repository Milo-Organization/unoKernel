"""Unpacks data. It can also pack it, but without making it smaller."""

import _data


class error(Exception):
    pass


def crc32(data, value=0, /):
    return _data.crc32(data, value)


def adler32(data, value=1, /):
    a, b = value & 0xFFFF, value >> 16
    for one in data:
        a = (a + one) % 65521
        b = (b + a) % 65521
    return b << 16 | a


def compress(data, /, level=-1, wbits=15):
    """Puts the data into the format, but without making it smaller."""
    result = b'\x78\x01'
    parts = [data[at:at + 65535] for at in range(0, len(data), 65535)] or [b'']
    for place, part in enumerate(parts):
        size = len(part)
        result += bytes([place == len(parts) - 1]) + size.to_bytes(2, 'little')
        result += (size ^ 0xFFFF).to_bytes(2, 'little') + part
    return result + adler32(data).to_bytes(4, 'big')


def _table(lengths):
    """Maps codes with their length to values."""
    code = 0
    table = {}
    for length in range(1, 16):
        code <<= 1
        for value, one in enumerate(lengths):
            if one == length:
                table[length, code] = value
                code += 1
    return table


def _inflate(data, at):
    result = bytearray()
    bits = count = 0

    def take(number):
        nonlocal bits, count, at
        while count < number:
            if at >= len(data):
                raise error('Error -5 while decompressing data: incomplete or truncated stream')
            bits |= data[at] << count
            at += 1
            count += 8
        value = bits & (1 << number) - 1
        bits >>= number
        count -= number
        return value

    def symbol(table):
        code = length = 0
        while True:
            code = code << 1 | take(1)
            length += 1
            if (length, code) in table:
                return table[length, code]
            if length > 15:
                raise error('Error -3 while decompressing data: invalid code')
    while True:
        is_last, kind = take(1), take(2)
        if kind == 0:
            bits = count = 0
            size = int.from_bytes(data[at:at + 2], 'little')
            result += data[at + 4:at + 4 + size]
            at += 4 + size
        elif kind == 3:
            raise error('Error -3 while decompressing data: invalid block type')
        else:
            if kind == 1:
                letters = _table([8] * 144 + [9] * 112 + [7] * 24 + [8] * 8)
                distances = _table([5] * 30)
            else:
                letter_count, distance_count, length_count = take(5) + 257, take(5) + 1, take(4) + 4
                lengths = [0] * 19
                for place in (16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15)[:length_count]:
                    lengths[place] = take(3)
                table = _table(lengths)
                lengths = []
                while len(lengths) < letter_count + distance_count:
                    value = symbol(table)
                    if value < 16:
                        lengths.append(value)
                    elif value == 16:
                        lengths += [lengths[-1]] * (take(2) + 3)
                    else:
                        lengths += [0] * (take(3) + 3 if value == 17 else take(7) + 11)
                letters, distances = _table(lengths[:letter_count]), _table(lengths[letter_count:])
            while (value := symbol(letters)) != 256:
                if value < 256:
                    result.append(value)
                    continue
                value -= 257
                if value < 8:
                    length = value + 3
                elif value == 28:
                    length = 258
                else:
                    more = value // 4 - 1
                    length = (4 + value % 4 << more) + 3 + take(more)
                value = symbol(distances)
                more = max(value // 2 - 1, 0)
                distance = (value if value < 4 else 2 + value % 2 << more) + 1 + take(more)
                if distance > len(result):
                    raise error('Error -3 while decompressing data: invalid distance too far back')
                for _ in range(length):
                    result.append(result[-distance])
        if is_last:
            return bytes(result), at


def decompress(data, /, wbits=15, bufsize=16384):
    if wbits < 0:
        return _inflate(data, 0)[0]
    if wbits > 15 and data[:2] == b'\x1f\x8b':
        import gzip
        return gzip.decompress(data)
    if len(data) < 2 or data[0] & 15 != 8 or int.from_bytes(data[:2], 'big') % 31:
        raise error('Error -3 while decompressing data: incorrect header check')
    result, at = _inflate(data, 2)
    if int.from_bytes(data[at:at + 4], 'big') != adler32(result):
        raise error('Error -3 while decompressing data: incorrect data check')
    return result


class _Unpacker:
    """Collects data, and unpacks it as soon as everything is there."""

    def __init__(self, wbits=15):
        self._wbits, self._data = wbits, b''
        self.eof, self.unused_data, self.unconsumed_tail = False, b'', b''

    def decompress(self, data, max_length=0, /):
        self._data += data
        return b'' if self.eof else self._try()

    def _try(self):
        try:
            result = decompress(self._data, self._wbits)
        except error as problem:
            if 'incomplete' not in str(problem) and 'data check' not in str(problem) and len(self._data) > 1:
                raise
            return b''
        self.eof = True
        return result

    def flush(self, length=0, /):
        return b''


class _Packer:
    def __init__(self, wbits):
        self._wbits, self._data = wbits, b''

    def compress(self, data, /):
        self._data += data
        return b''

    def flush(self, mode=4, /):
        result, self._data = compress(self._data), b''
        return result[2:-4] if self._wbits < 0 else result


def decompressobj(wbits=15, zdict=b''):
    return _Unpacker(wbits)


def compressobj(level=-1, method=8, wbits=15, memLevel=8, strategy=0, zdict=None):
    return _Packer(wbits)


DEFLATED, MAX_WBITS = 8, 15
Z_BEST_SPEED, Z_BEST_COMPRESSION, Z_DEFAULT_COMPRESSION, Z_FINISH = 1, 9, -1, 4

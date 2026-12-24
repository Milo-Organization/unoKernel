"""Unpacks files that end in .gz, and makes them, but without making them smaller."""

import zlib as _zlib


class BadGzipFile(OSError):
    pass


def compress(data, compresslevel=9, *, mtime=None):
    end = _zlib.crc32(data).to_bytes(4, 'little') + (len(data) & 0xFFFFFFFF).to_bytes(4, 'little')
    return b'\x1f\x8b\x08\0\0\0\0\0\0\xff' + _zlib.compress(data)[2:-4] + end


def decompress(data):
    result = b''
    while data:
        if data[:2] != b'\x1f\x8b':
            raise BadGzipFile(f'Not a gzipped file ({data[:2]!r})')
        flags, at = data[3], 10
        if flags & 4:
            at += 2 + int.from_bytes(data[at:at + 2], 'little')
        for flag in (8, 16):
            if flags & flag:
                at = data.index(b'\0', at) + 1
        if flags & 2:
            at += 2
        part, at = _zlib._inflate(data, at)
        if int.from_bytes(data[at:at + 4], 'little') != _zlib.crc32(part):
            raise BadGzipFile('CRC check failed')
        result += part
        data = data[at + 8:].lstrip(b'\0')
    return result


def open(filename, mode='rb', compresslevel=9, encoding=None, errors=None, newline=None):
    import builtins
    import io
    if 'r' in mode:
        with builtins.open(filename, 'rb') as file:
            data = decompress(file.read())
        return io.StringIO(data.decode()) if 't' in mode else io.BytesIO(data)

    return _Writer(filename, io.StringIO() if 't' in mode else io.BytesIO())


class _Writer:
    def __init__(self, filename, file):
        self._name, self._file = filename, file

    def __getattr__(self, name):
        return getattr(self._file, name)

    def __enter__(self):
        return self

    def __exit__(self, *error):
        self.close()

    def close(self):
        import builtins
        if self._file.closed:
            return
        data = self._file.getvalue()
        with builtins.open(self._name, 'wb') as file:
            file.write(compress(data.encode() if isinstance(data, str) else data))
        self._file.close()

"""Reads and writes JSON."""

import _json


class JSONDecodeError(ValueError):
    def __init__(self, msg, doc, pos):
        line = doc.count('\n', 0, pos) + 1
        column = pos - doc.rfind('\n', 0, pos)
        super().__init__(f'{msg}: line {line} column {column} (char {pos})')
        self.msg, self.doc, self.pos, self.lineno, self.colno = msg, doc, pos, line, column


def _read(text, start, object_hook, object_pairs_hook, parse_int, parse_float):
    try:
        return _json.read(text, start, object_hook, object_pairs_hook, parse_int, parse_float)
    except ValueError as error:
        if len(error.args) == 2 and isinstance(error.args[1], int):
            raise JSONDecodeError(error.args[0], text, error.args[1]) from None
        raise


def loads(s, *, cls=None, object_hook=None, parse_float=None, parse_int=None, parse_constant=None,
          object_pairs_hook=None, **named):
    if isinstance(s, bytes):
        s = s.decode('utf-8-sig')
    elif not isinstance(s, str):
        raise TypeError(f'the JSON object must be str, bytes or bytearray, not {type(s).__name__}')
    elif s.startswith('\ufeff'):
        raise JSONDecodeError('Unexpected UTF-8 BOM (decode using utf-8-sig)', s, 0)
    if cls is not None:
        return cls(**named).decode(s)
    value, end, is_all = _read(s, 0, object_hook, object_pairs_hook, parse_int, parse_float)
    if not is_all:
        raise JSONDecodeError('Extra data', s, end)
    return value


def load(fp, **named):
    return loads(fp.read(), **named)


class JSONDecoder:
    def __init__(self, *, object_hook=None, parse_float=None, parse_int=None, object_pairs_hook=None,
                 parse_constant=None, strict=True):
        self._named = dict(object_hook=object_hook, parse_float=parse_float, parse_int=parse_int,
                           object_pairs_hook=object_pairs_hook)

    def decode(self, s):
        return loads(s, **self._named)

    def raw_decode(self, s, idx=0):
        # This ends right after the value.
        value, end, _ = _read(s, idx, **self._named)
        while end > idx and s[end - 1] in ' \t\n\r':
            end -= 1
        return value, end


class JSONEncoder:
    def __init__(self, *, skipkeys=False, ensure_ascii=True, check_circular=True, allow_nan=True,
                 sort_keys=False, indent=None, separators=None, default=None):
        self.skipkeys = skipkeys
        self.ensure_ascii = ensure_ascii
        self.allow_nan = allow_nan
        self.sort_keys = sort_keys
        self.indent = indent
        self.item_separator = ', ' if indent is None else ','
        self.key_separator = ': '
        if separators is not None:
            self.item_separator, self.key_separator = separators
        if default is not None:
            self.default = default

    def default(self, o):
        raise TypeError(f'Object of type {type(o).__name__} is not JSON serializable')

    def encode(self, o):
        indent = self.indent
        if indent is not None and not isinstance(indent, str):
            indent = ' ' * indent
        return _json.write(o, indent, self.item_separator, self.key_separator, self.ensure_ascii,
                           self.sort_keys, self.skipkeys, self.allow_nan, self.default)

    def iterencode(self, o):
        yield self.encode(o)


def dumps(obj, *, cls=None, **named):
    return (cls or JSONEncoder)(**named).encode(obj)


def dump(obj, fp, **named):
    fp.write(dumps(obj, **named))


def _main():
    import argparse
    import sys
    parser = argparse.ArgumentParser(prog='json', description='Checks JSON, and shows it with one thing on each line.')
    parser.add_argument('infile')
    parser.add_argument('outfile', nargs='?')
    parser.add_argument('--sort-keys', action='store_true')
    parser.add_argument('--indent', type=int, default=4)
    parser.add_argument('--no-ensure-ascii', dest='ensure_ascii', action='store_false')
    given = parser.parse_args()
    try:
        with open(given.infile) as file:
            text = dumps(load(file), indent=given.indent, sort_keys=given.sort_keys, ensure_ascii=given.ensure_ascii)
        if given.outfile:
            with open(given.outfile, 'w') as file:
                file.write(text + '\n')
        else:
            print(text)
    except (OSError, ValueError) as error:
        sys.exit(str(error))


if __name__ == '__main__':
    _main()

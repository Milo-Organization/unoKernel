"""Letters by kind, and texts with gaps."""

ascii_lowercase = 'abcdefghijklmnopqrstuvwxyz'
ascii_uppercase = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'
ascii_letters = ascii_lowercase + ascii_uppercase
digits = '0123456789'
hexdigits = digits + 'abcdefABCDEF'
octdigits = '01234567'
punctuation = r"""!"#$%&'()*+,-./:;<=>?@[\]^_`{|}~"""
whitespace = ' \t\n\r\v\f'
printable = digits + ascii_letters + punctuation + whitespace


def capwords(s, sep=None):
    return (sep or ' ').join([word.capitalize() for word in s.split(sep)])


class Template:
    delimiter = '$'

    def __init__(self, template):
        self.template = template

    def _fill(self, names, is_safe):
        import re
        sign = re.escape(self.delimiter)
        pattern = rf'{sign}(?:({sign})|([_a-zA-Z][_a-zA-Z0-9]*)|\{{([_a-zA-Z][_a-zA-Z0-9]*)\}}|())'

        def change(found):
            if found[1]:
                return self.delimiter
            name = found[2] or found[3]
            if name is None:
                if is_safe:
                    return found[0]
                before = self.template[:found.start()]
                line = before.count('\n') + 1
                column = found.start() - before.rfind('\n')
                raise ValueError(f'Invalid placeholder in string: line {line}, col {column}')
            if is_safe and name not in names:
                return found[0]
            return str(names[name])
        return re.sub(pattern, change, self.template)

    def substitute(self, mapping={}, /, **named):
        return self._fill({**mapping, **named}, False)

    def safe_substitute(self, mapping={}, /, **named):
        return self._fill({**mapping, **named}, True)


class Formatter:
    def format(self, format_string, /, *args, **kwargs):
        return format_string.format(*args, **kwargs)

    def vformat(self, format_string, args, kwargs):
        return format_string.format(*args, **kwargs)

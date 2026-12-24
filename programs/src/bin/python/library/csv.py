"""Tables as texts with commas."""

QUOTE_MINIMAL, QUOTE_ALL, QUOTE_NONNUMERIC, QUOTE_NONE = range(4)


class Error(Exception):
    pass


class Dialect:
    delimiter = ','
    quotechar = '"'
    doublequote = True
    escapechar = None
    lineterminator = '\r\n'
    quoting = QUOTE_MINIMAL
    skipinitialspace = False
    strict = False


class excel(Dialect):
    pass


class excel_tab(excel):
    delimiter = '\t'


class unix_dialect(Dialect):
    quoting = QUOTE_ALL
    lineterminator = '\n'


_known = {'excel': excel, 'excel-tab': excel_tab, 'unix': unix_dialect}


def register_dialect(name, dialect=excel, **options):
    _known[name] = _options(dialect, options)


def unregister_dialect(name):
    del _known[name]


def get_dialect(name):
    if name not in _known:
        raise Error('unknown dialect')
    return _known[name]


def list_dialects():
    return list(_known)


def _options(dialect, options):
    if isinstance(dialect, str):
        dialect = get_dialect(dialect)
    result = Dialect()
    for name in ('delimiter', 'quotechar', 'doublequote', 'escapechar', 'lineterminator', 'quoting',
                 'skipinitialspace', 'strict'):
        setattr(result, name, options.pop(name, getattr(dialect, name)))
    if options:
        raise TypeError(f'{next(iter(options))!r} is an invalid keyword argument for this function')
    if not isinstance(result.delimiter, str) or len(result.delimiter) != 1:
        raise TypeError('"delimiter" must be a 1-character string')
    return result


class reader:
    def __init__(self, csvfile, dialect='excel', **options):
        self.dialect = _options(dialect, options)
        self._lines = iter(csvfile)
        self.line_num = 0

    def __iter__(self):
        return self

    def __next__(self):
        rules = self.dialect
        delimiter, quote, escape = rules.delimiter, rules.quotechar, rules.escapechar
        if rules.quoting == QUOTE_NONE:
            quote = None
        row, field = [], ''
        in_quotes = was_quoted = False

        def done(field, was_quoted):
            if rules.quoting == QUOTE_NONNUMERIC and not was_quoted:
                return float(field)
            return field
        while True:
            try:
                line = next(self._lines)
            except StopIteration:
                if in_quotes:
                    if rules.strict:
                        raise Error('unexpected end of data') from None
                    row.append(done(field, was_quoted))
                    return row
                raise
            self.line_num += 1
            if not in_quotes and not line.strip('\r\n') and not row:
                return []
            at = 0
            while at < len(line):
                letter = line[at]
                at += 1
                if in_quotes:
                    if letter == quote:
                        if rules.doublequote and line[at:at + 1] == quote:
                            field += quote
                            at += 1
                        else:
                            in_quotes = False
                    elif letter == escape:
                        field += line[at:at + 1]
                        at += 1
                    else:
                        field += letter
                elif letter == delimiter:
                    row.append(done(field, was_quoted))
                    field, was_quoted = '', False
                elif letter in '\r\n':
                    break
                elif letter == quote and not field:
                    in_quotes = was_quoted = True
                elif letter == escape:
                    field += line[at:at + 1]
                    at += 1
                elif letter == ' ' and rules.skipinitialspace and not field:
                    pass
                else:
                    field += letter
            if not in_quotes:
                row.append(done(field, was_quoted))
                return row


class writer:
    def __init__(self, csvfile, dialect='excel', **options):
        self.dialect = _options(dialect, options)
        self._file = csvfile

    def _field(self, value, is_alone):
        rules = self.dialect
        text = '' if value is None else repr(value) if isinstance(value, float) else str(value)
        quote = rules.quotechar
        needs = any(letter in text for letter in (rules.delimiter, quote, '\r', '\n') if letter)
        if rules.quoting == QUOTE_NONE:
            if needs:
                if rules.escapechar is None:
                    raise Error('need to escape, but no escapechar set')
                for letter in (rules.escapechar, rules.delimiter, quote, '\n', '\r'):
                    text = text.replace(letter, rules.escapechar + letter)
            return text
        if rules.quoting == QUOTE_ALL or needs or is_alone and not text \
                or rules.quoting == QUOTE_NONNUMERIC and not isinstance(value, (int, float)):
            inside = text.replace(quote, quote * 2 if rules.doublequote else (rules.escapechar or '') + quote)
            return quote + inside + quote
        return text

    def writerow(self, row):
        row = list(row)
        text = self.dialect.delimiter.join([self._field(value, len(row) == 1) for value in row])
        return self._file.write(text + self.dialect.lineterminator)

    def writerows(self, rows):
        for row in rows:
            self.writerow(row)


class DictReader:
    def __init__(self, f, fieldnames=None, restkey=None, restval=None, dialect='excel', **options):
        self.reader = reader(f, dialect, **options)
        self._fieldnames = fieldnames
        self.restkey, self.restval = restkey, restval

    @property
    def fieldnames(self):
        if self._fieldnames is None:
            self._fieldnames = next(self.reader, None)
        return self._fieldnames

    @fieldnames.setter
    def fieldnames(self, value):
        self._fieldnames = value

    @property
    def line_num(self):
        return self.reader.line_num

    def __iter__(self):
        return self

    def __next__(self):
        names = self.fieldnames
        row = next(self.reader)
        while not row:
            row = next(self.reader)
        result = dict(zip(names, row))
        if len(row) > len(names):
            result[self.restkey] = row[len(names):]
        for name in names[len(row):]:
            result[name] = self.restval
        return result


class DictWriter:
    def __init__(self, f, fieldnames, restval='', extrasaction='raise', dialect='excel', **options):
        self.fieldnames = list(fieldnames)
        self.restval, self.extrasaction = restval, extrasaction
        self.writer = writer(f, dialect, **options)

    def writeheader(self):
        return self.writerow(dict(zip(self.fieldnames, self.fieldnames)))

    def writerow(self, rowdict):
        more = [name for name in rowdict if name not in self.fieldnames]
        if more and self.extrasaction == 'raise':
            raise ValueError('dict contains fields not in fieldnames: ' + ', '.join(map(repr, more)))
        return self.writer.writerow([rowdict.get(name, self.restval) for name in self.fieldnames])

    def writerows(self, rowdicts):
        for one in rowdicts:
            self.writerow(one)

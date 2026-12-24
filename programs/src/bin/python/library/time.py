"""The clock. This device only knows its own time, so there are no time zones."""

import _time
from _time import sleep, time, time_ns
from collections import namedtuple as _namedtuple

monotonic = perf_counter = process_time = thread_time = _time.uptime
monotonic_ns = perf_counter_ns = process_time_ns = thread_time_ns = _time.uptime_ns
timezone = altzone = daylight = 0
tzname = ('UTC', 'UTC')

_DAYS = ('Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday')
_MONTHS = ('January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September',
           'October', 'November', 'December')


class struct_time(tuple):
    _names = ('tm_year', 'tm_mon', 'tm_mday', 'tm_hour', 'tm_min', 'tm_sec', 'tm_wday', 'tm_yday',
              'tm_isdst')
    n_fields = 11
    tm_zone = 'UTC'
    tm_gmtoff = 0

    def __getattr__(self, name):
        if name in self._names:
            return self[self._names.index(name)]
        raise AttributeError(f"'time.struct_time' object has no attribute '{name}'")

    def __repr__(self):
        parts = ', '.join([f'{name}={value}' for name, value in zip(self._names, self)])
        return f'time.struct_time({parts})'


def gmtime(secs=None):
    import datetime
    secs = int((time() if secs is None else secs) // 1)
    days, rest = divmod(secs, 86400)
    day = datetime.date.fromordinal(days + 719163)
    first = datetime.date(day.year, 1, 1).toordinal()
    return struct_time((day.year, day.month, day.day, rest // 3600, rest // 60 % 60, rest % 60,
                        day.weekday(), day.toordinal() - first + 1, 0))


localtime = gmtime


def mktime(t):
    import datetime
    days = datetime.date(t[0], t[1], 1).toordinal() + t[2] - 1 - 719163
    return float(days * 86400 + t[3] * 3600 + t[4] * 60 + t[5])


def asctime(t=None):
    t = gmtime() if t is None else t
    return (f'{_DAYS[t[6]][:3]} {_MONTHS[t[1] - 1][:3]} {t[2]:2} '
            f'{t[3]:02}:{t[4]:02}:{t[5]:02} {t[0]}')


def ctime(secs=None):
    return asctime(gmtime(secs))


def strftime(format, t=None):
    return _format(format, gmtime() if t is None else t, 0, '')


def _format(format, t, microsecond, zone, zone_name=''):
    year, month, day, hour, minute, second, weekday, yearday = tuple(t)[:8]
    values = {
        'Y': lambda: str(year), 'm': lambda: f'{month:02}', 'd': lambda: f'{day:02}',
        'H': lambda: f'{hour:02}', 'M': lambda: f'{minute:02}', 'S': lambda: f'{second:02}',
        'I': lambda: f'{(hour - 1) % 12 + 1:02}', 'p': lambda: 'AM' if hour < 12 else 'PM',
        'y': lambda: f'{year % 100:02}', 'C': lambda: f'{year // 100:02}',
        'a': lambda: _DAYS[weekday][:3], 'A': lambda: _DAYS[weekday],
        'b': lambda: _MONTHS[month - 1][:3], 'B': lambda: _MONTHS[month - 1],
        'h': lambda: _MONTHS[month - 1][:3], 'e': lambda: f'{day:2}',
        'j': lambda: f'{yearday:03}', 'w': lambda: str((weekday + 1) % 7),
        'u': lambda: str(weekday + 1), 'f': lambda: f'{microsecond:06}',
        'U': lambda: f'{(yearday + 6 - (weekday + 1) % 7) // 7:02}',
        'W': lambda: f'{(yearday + 6 - weekday) // 7:02}',
        'z': lambda: zone, 'Z': lambda: zone_name, 'n': lambda: '\n', 't': lambda: '\t', '%': lambda: '%',
        'c': lambda: asctime(t), 'x': lambda: f'{month:02}/{day:02}/{year % 100:02}',
        'D': lambda: f'{month:02}/{day:02}/{year % 100:02}',
        'X': lambda: f'{hour:02}:{minute:02}:{second:02}', 'F': lambda: f'{year}-{month:02}-{day:02}',
        'T': lambda: f'{hour:02}:{minute:02}:{second:02}', 'R': lambda: f'{hour:02}:{minute:02}',
        's': lambda: str(int(mktime(t))),
    }

    def iso():
        import datetime
        return datetime.date(year, month, day).isocalendar()
    values['G'] = lambda: str(iso()[0])
    values['V'] = lambda: f'{iso()[1]:02}'
    result = ''
    at = 0
    while at < len(format):
        letter = format[at]
        at += 1
        if letter == '%' and at < len(format):
            letter = format[at]
            at += 1
            if letter in '-#' and at < len(format):
                # Without zeros in front.
                letter = format[at]
                at += 1
                result += values[letter]().lstrip('0 ') or '0'
            else:
                result += values[letter]() if letter in values else '%' + letter
        else:
            result += letter
    return result


def _parse(text, format):
    """Returns the values by their letters."""
    import re
    patterns = {
        'Y': r'\d{4}', 'm': r'1[0-2]|0[1-9]|[1-9]', 'd': r'3[01]|[12]\d|0[1-9]|[1-9]| [1-9]',
        'H': r'2[0-3]|[01]\d|\d', 'I': r'1[0-2]|0[1-9]|[1-9]', 'M': r'[0-5]\d|\d',
        'S': r'6[01]|[0-5]\d|\d', 'f': r'\d{1,6}', 'y': r'\d\d', 'p': 'am|pm',
        'j': r'36[0-6]|3[0-5]\d|[12]\d\d|0[1-9]\d|00[1-9]|[1-9]\d|0[1-9]|[1-9]',
        'w': '[0-6]', 'z': r'[+-]\d\d:?[0-5]\d(?::?[0-5]\d)?|Z', 'Z': r'UTC|GMT|',
        'A': '|'.join(_DAYS), 'a': '|'.join([one[:3] for one in _DAYS]),
        'B': '|'.join(_MONTHS), 'b': '|'.join([one[:3] for one in _MONTHS]),
    }
    for letter, full in {'c': '%a %b %d %H:%M:%S %Y', 'x': '%m/%d/%y', 'X': '%H:%M:%S',
                         'T': '%H:%M:%S', 'D': '%m/%d/%y', 'F': '%Y-%m-%d', 'R': '%H:%M'}.items():
        format = format.replace('%' + letter, full)
    pattern = ''
    letters = []
    at = 0
    while at < len(format):
        letter = format[at]
        at += 1
        if letter.isspace():
            pattern += r'\s*' if pattern.endswith(r'\s*') else r'\s+'
        elif letter != '%':
            pattern += re.escape(letter)
        else:
            letter = format[at:at + 1]
            at += 1
            if letter == '%':
                pattern += '%'
            elif letter in patterns:
                pattern += f'({patterns[letter]})'
                letters.append(letter)
            else:
                raise ValueError(f"'{letter}' is a bad directive in format '{format}'")
    found = re.match(pattern, text, re.I)
    if found is None:
        raise ValueError(f'time data {text!r} does not match format {format!r}')
    if found.end() != len(text):
        raise ValueError(f'unconverted data remains: {text[found.end():]}')
    values = dict(zip(letters, found.groups()))
    result = {'year': 1900, 'month': 1, 'day': 1, 'hour': 0, 'minute': 0, 'second': 0,
              'microsecond': 0, 'zone': values.get('z')}
    for letter, value in values.items():
        value = value.strip()
        if letter in 'YmdHMS':
            name = {'Y': 'year', 'm': 'month', 'd': 'day', 'H': 'hour', 'M': 'minute', 'S': 'second'}
            result[name[letter]] = int(value)
        elif letter == 'y':
            result['year'] = int(value) + (1900 if int(value) > 68 else 2000)
        elif letter == 'f':
            result['microsecond'] = int(value.ljust(6, '0'))
        elif letter == 'I':
            result['hour'] = int(value) % 12 + (12 if (values.get('p') or '').lower() == 'pm' else 0)
        elif letter in 'Bb':
            result['month'] = [one[:3].lower() for one in _MONTHS].index(value[:3].lower()) + 1
        elif letter == 'j':
            result['yearday'] = int(value)
    if 'yearday' in result:
        import datetime
        day = datetime.date(result['year'], 1, 1) + datetime.timedelta(result.pop('yearday') - 1)
        result['month'], result['day'] = day.month, day.day
    return result


def strptime(string, format='%a %b %d %H:%M:%S %Y'):
    import datetime
    parts = _parse(string, format)
    del parts['zone']
    return struct_time((*datetime.datetime(**parts).timetuple()[:8], -1))

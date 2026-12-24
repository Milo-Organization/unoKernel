"""Days and times."""

import time as _time

MINYEAR = 1
MAXYEAR = 9999
_BEFORE = (0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334)
_LENGTHS = (31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31)


def _is_leap(year):
    return year % 4 == 0 and (year % 100 != 0 or year % 400 == 0)


def _days_in(year, month):
    return 29 if month == 2 and _is_leap(year) else _LENGTHS[month - 1]


def _whole(value):
    if isinstance(value, float):
        raise TypeError("'float' object cannot be interpreted as an integer")
    return value.__index__()


class timedelta:
    __slots__ = ('_days', '_seconds', '_microseconds')

    def __new__(cls, days=0, seconds=0, microseconds=0, milliseconds=0, minutes=0, hours=0, weeks=0):
        days += weeks * 7
        seconds += minutes * 60 + hours * 3600
        microseconds += milliseconds * 1000
        if isinstance(days, float) or isinstance(seconds, float) or isinstance(microseconds, float):
            # Floats lose nothing this way if they are parts of days or seconds.
            whole = int(days // 1)
            seconds += (days - whole) * 86400
            days = whole
            whole = int(seconds // 1)
            microseconds = round(microseconds + (seconds - whole) * 1000000)
            seconds = whole
        more, microseconds = divmod(microseconds, 1000000)
        more, seconds = divmod(seconds + more, 86400)
        days += more
        if abs(days) > 999999999:
            raise OverflowError(f'days={days}; must have magnitude <= 999999999')
        self = object.__new__(cls)
        self._days, self._seconds, self._microseconds = days, seconds, microseconds
        return self

    days = property(lambda self: self._days)
    seconds = property(lambda self: self._seconds)
    microseconds = property(lambda self: self._microseconds)

    def _all(self):
        return (self._days * 86400 + self._seconds) * 1000000 + self._microseconds

    def total_seconds(self):
        return self._all() / 1000000

    def __repr__(self):
        parts = [f'{name}={value}' for name, value in
                 (('days', self._days), ('seconds', self._seconds), ('microseconds', self._microseconds))
                 if value]
        return f"datetime.timedelta({', '.join(parts) or 0})"

    def __str__(self):
        minutes, seconds = divmod(self._seconds, 60)
        text = f'{minutes // 60}:{minutes % 60:02}:{seconds:02}'
        if self._days:
            text = f"{self._days} day{'' if abs(self._days) == 1 else 's'}, {text}"
        return text + (f'.{self._microseconds:06}' if self._microseconds else '')

    def __add__(self, other):
        if not isinstance(other, timedelta):
            return NotImplemented
        return timedelta(self._days + other._days, self._seconds + other._seconds,
                         self._microseconds + other._microseconds)

    __radd__ = __add__

    def __neg__(self):
        return timedelta(-self._days, -self._seconds, -self._microseconds)

    def __pos__(self):
        return self

    def __abs__(self):
        return -self if self._days < 0 else self

    def __sub__(self, other):
        return self + -other if isinstance(other, timedelta) else NotImplemented

    def __rsub__(self, other):
        return -self + other if isinstance(other, timedelta) else NotImplemented

    def __mul__(self, other):
        if isinstance(other, int):
            return timedelta(self._days * other, self._seconds * other, self._microseconds * other)
        if isinstance(other, float):
            return timedelta(microseconds=round(self._all() * other))
        return NotImplemented

    __rmul__ = __mul__

    def __floordiv__(self, other):
        if isinstance(other, timedelta):
            return self._all() // other._all()
        return timedelta(microseconds=self._all() // other) if isinstance(other, int) else NotImplemented

    def __truediv__(self, other):
        if isinstance(other, timedelta):
            return self._all() / other._all()
        if isinstance(other, (int, float)):
            return timedelta(microseconds=round(self._all() / other))
        return NotImplemented

    def __mod__(self, other):
        return timedelta(microseconds=self._all() % other._all())

    def __divmod__(self, other):
        count, rest = divmod(self._all(), other._all())
        return count, timedelta(microseconds=rest)

    def __bool__(self):
        return self._all() != 0

    def __hash__(self):
        return hash(self._all())

    def __eq__(self, other):
        return self._all() == other._all() if isinstance(other, timedelta) else NotImplemented

    def __lt__(self, other):
        return self._all() < other._all() if isinstance(other, timedelta) else NotImplemented

    def __le__(self, other):
        return self._all() <= other._all() if isinstance(other, timedelta) else NotImplemented

    def __gt__(self, other):
        return self._all() > other._all() if isinstance(other, timedelta) else NotImplemented

    def __ge__(self, other):
        return self._all() >= other._all() if isinstance(other, timedelta) else NotImplemented


timedelta.min = timedelta(-999999999)
timedelta.max = timedelta(999999999, 86399, 999999)
timedelta.resolution = timedelta(microseconds=1)


class _Compared:
    def _other(self, other):
        return type(other) is type(self) or isinstance(other, type(self))

    def __eq__(self, other):
        return self._key() == other._key() if self._other(other) else NotImplemented

    def __lt__(self, other):
        return self._pair(other, lambda a, b: a < b)

    def __le__(self, other):
        return self._pair(other, lambda a, b: a <= b)

    def __gt__(self, other):
        return self._pair(other, lambda a, b: a > b)

    def __ge__(self, other):
        return self._pair(other, lambda a, b: a >= b)

    def _pair(self, other, compare):
        if not self._other(other):
            return NotImplemented
        if (getattr(self, 'tzinfo', None) is None) != (getattr(other, 'tzinfo', None) is None):
            raise TypeError("can't compare offset-naive and offset-aware datetimes")
        return compare(self._key(), other._key())

    def __hash__(self):
        return hash(self._key())


def _check_date(year, month, day):
    if not MINYEAR <= year <= MAXYEAR:
        raise ValueError(f'year must be in 1..9999, not {year}')
    if not 1 <= month <= 12:
        raise ValueError(f'month must be in 1..12, not {month}')
    if not 1 <= day <= _days_in(year, month):
        raise ValueError(f'day {day} must be in range 1..{_days_in(year, month)} for month {month} in year {year}')


class date(_Compared):
    def __init__(self, year, month, day):
        _check_date(_whole(year), _whole(month), _whole(day))
        self._year, self._month, self._day = year, month, day

    year = property(lambda self: self._year)
    month = property(lambda self: self._month)
    day = property(lambda self: self._day)

    @classmethod
    def today(cls):
        return cls.fromtimestamp(_time.time())

    @classmethod
    def fromtimestamp(cls, timestamp):
        return cls.fromordinal(int(timestamp // 86400) + 719163)

    @classmethod
    def fromordinal(cls, n):
        if n < 1:
            raise ValueError('ordinal must be >= 1')
        parts, rest = divmod(n - 1, 146097)
        year = parts * 400 + 1
        parts, rest = divmod(rest, 36524)
        if parts == 4:
            return cls(year + 399, 12, 31)
        year += parts * 100
        parts, rest = divmod(rest, 1461)
        year += parts * 4
        parts, rest = divmod(rest, 365)
        if parts == 4:
            return cls(year + 3, 12, 31)
        year += parts
        month = 1
        while rest >= _days_in(year, month):
            rest -= _days_in(year, month)
            month += 1
        return cls(year, month, rest + 1)

    @classmethod
    def fromisoformat(cls, date_string):
        parts = date_string.split('-') if '-' in date_string else [date_string[:4], date_string[4:6], date_string[6:]]
        if len(parts) != 3 or [len(one) for one in parts] != [4, 2, 2] or not ''.join(parts).isdigit():
            raise ValueError(f'Invalid isoformat string: {date_string!r}')
        return cls(*[int(one) for one in parts])

    @classmethod
    def fromisocalendar(cls, year, week, day):
        fourth = date(year, 1, 4)
        return cls.fromordinal(fourth.toordinal() - fourth.weekday() + (week - 1) * 7 + day - 1)

    @classmethod
    def strptime(cls, date_string, format):
        return datetime.strptime(date_string, format).date()

    def toordinal(self):
        before = self._year - 1
        days = before * 365 + before // 4 - before // 100 + before // 400
        leap = self._month > 2 and _is_leap(self._year)
        return days + _BEFORE[self._month - 1] + leap + self._day

    def weekday(self):
        return (self.toordinal() + 6) % 7

    def isoweekday(self):
        return self.weekday() + 1

    def isocalendar(self):
        # The week belongs to the year that has its Thursday.
        thursday = self.toordinal() - self.weekday() + 3
        year = date.fromordinal(thursday).year
        week = (thursday - date(year, 1, 1).toordinal()) // 7 + 1
        return _IsoCalendar((year, week, self.isoweekday()))

    def isoformat(self):
        return f'{self._year:04}-{self._month:02}-{self._day:02}'

    __str__ = isoformat

    def ctime(self):
        return _time.asctime(self.timetuple())

    def timetuple(self):
        yearday = self.toordinal() - date(self._year, 1, 1).toordinal() + 1
        return _time.struct_time((self._year, self._month, self._day, 0, 0, 0, self.weekday(), yearday, -1))

    def strftime(self, format):
        return _time._format(format, self.timetuple(), 0, '')

    def __format__(self, format):
        return self.strftime(format) if format else str(self)

    def replace(self, year=None, month=None, day=None):
        return type(self)(year or self._year, month or self._month, day or self._day)

    __replace__ = replace

    def _key(self):
        return self._year, self._month, self._day

    __hash__ = _Compared.__hash__

    def __add__(self, other):
        if not isinstance(other, timedelta):
            return NotImplemented
        days = self.toordinal() + other.days
        if not 1 <= days <= 3652059:
            raise OverflowError('date value out of range')
        return type(self).fromordinal(days)

    __radd__ = __add__

    def __sub__(self, other):
        if isinstance(other, timedelta):
            return self + timedelta(-other.days)
        if isinstance(other, date):
            return timedelta(self.toordinal() - other.toordinal())
        return NotImplemented

    def __repr__(self):
        return f'datetime.date({self._year}, {self._month}, {self._day})'


class _IsoCalendar(tuple):
    year = property(lambda self: self[0])
    week = property(lambda self: self[1])
    weekday = property(lambda self: self[2])

    def __repr__(self):
        return f'datetime.IsoCalendarDate(year={self[0]}, week={self[1]}, weekday={self[2]})'


class tzinfo:
    def utcoffset(self, dt):
        raise NotImplementedError('a tzinfo subclass must implement utcoffset()')

    def tzname(self, dt):
        raise NotImplementedError('a tzinfo subclass must implement tzname()')

    def dst(self, dt):
        return None

    def fromutc(self, dt):
        return dt + self.utcoffset(dt)


class timezone(tzinfo):
    def __init__(self, offset, name=None):
        if not isinstance(offset, timedelta):
            raise TypeError('offset must be a timedelta')
        if not timedelta(-1) < offset < timedelta(1):
            raise ValueError('offset must be a timedelta strictly between -timedelta(hours=24) '
                             f'and timedelta(hours=24), not {offset!r}')
        self._offset = offset
        self._name = name

    def utcoffset(self, dt):
        return self._offset

    def tzname(self, dt):
        if self._name is not None:
            return self._name
        return 'UTC' + (_offset_text(self._offset) if self._offset else '')

    def __eq__(self, other):
        return isinstance(other, timezone) and self._offset == other._offset

    def __hash__(self):
        return hash(self._offset)

    def __str__(self):
        return self.tzname(None)

    def __repr__(self):
        if self is timezone.utc:
            return 'datetime.timezone.utc'
        end = '' if self._name is None else f', {self._name!r}'
        return f'datetime.timezone({self._offset!r}{end})'


timezone.utc = UTC = timezone(timedelta(0))


def _offset_text(offset, between=':'):
    if offset is None:
        return ''
    sign = '-' if offset < timedelta(0) else '+'
    seconds = abs(offset).seconds
    text = f'{sign}{seconds // 3600:02}{between}{seconds // 60 % 60:02}'
    return text + (f'{between}{seconds % 60:02}' if seconds % 60 else '')


def _read_offset(text):
    if text in ('Z', 'z'):
        return timezone.utc
    digits = text[1:].replace(':', '')
    seconds = int(digits[:2]) * 3600 + int(digits[2:4]) * 60 + int(digits[4:6] or 0)
    offset = timedelta(seconds=-seconds if text[0] == '-' else seconds)
    return timezone(offset) if offset else timezone.utc


def _check_time(hour, minute, second, microsecond):
    for name, value, most in (('hour', hour, 23), ('minute', minute, 59), ('second', second, 59),
                              ('microsecond', microsecond, 999999)):
        if not 0 <= _whole(value) <= most:
            raise ValueError(f'{name} must be in 0..{most}, not {value}')


def _time_text(value, timespec):
    parts = {
        'hours': f'{value.hour:02}', 'minutes': f'{value.hour:02}:{value.minute:02}',
        'seconds': f'{value.hour:02}:{value.minute:02}:{value.second:02}',
    }
    parts['milliseconds'] = parts['seconds'] + f'.{value.microsecond // 1000:03}'
    parts['microseconds'] = parts['seconds'] + f'.{value.microsecond:06}'
    parts['auto'] = parts['microseconds' if value.microsecond else 'seconds']
    if timespec not in parts:
        raise ValueError('Unknown timespec value')
    return parts[timespec] + _offset_text(value.utcoffset())


def _read_time(text):
    zone = None
    for place, letter in enumerate(text):
        if letter in '+-Zz':
            text, zone = text[:place], _read_offset(text[place:])
            break
    text, _, part = text.replace(',', '.').partition('.')
    digits = text.replace(':', '')
    if not digits.isdigit() or len(digits) not in (2, 4, 6) or part and not part.isdigit():
        raise ValueError
    parts = [int(digits[at:at + 2]) for at in range(0, len(digits), 2)]
    parts += [0] * (3 - len(parts))
    return (*parts, int(part[:6].ljust(6, '0')) if part else 0, zone)


class time(_Compared):
    def __init__(self, hour=0, minute=0, second=0, microsecond=0, tzinfo=None, *, fold=0):
        _check_time(hour, minute, second, microsecond)
        self.hour, self.minute, self.second = hour, minute, second
        self.microsecond, self.tzinfo, self.fold = microsecond, tzinfo, fold

    @classmethod
    def fromisoformat(cls, time_string):
        try:
            return cls(*_read_time(time_string.removeprefix('T')))
        except ValueError:
            raise ValueError(f'Invalid isoformat string: {time_string!r}') from None

    def utcoffset(self):
        return None if self.tzinfo is None else self.tzinfo.utcoffset(None)

    def tzname(self):
        return None if self.tzinfo is None else self.tzinfo.tzname(None)

    def _key(self):
        own = timedelta(0, self.second, self.microsecond, 0, self.minute, self.hour)
        return own - (self.utcoffset() or timedelta(0))

    __hash__ = _Compared.__hash__

    def isoformat(self, timespec='auto'):
        return _time_text(self, timespec)

    __str__ = isoformat

    def strftime(self, format):
        t = _time.struct_time((1900, 1, 1, self.hour, self.minute, self.second, 0, 1, -1))
        return _time._format(format, t, self.microsecond, _offset_text(self.utcoffset(), ''), self.tzname() or '')

    def __format__(self, format):
        return self.strftime(format) if format else str(self)

    def replace(self, hour=None, minute=None, second=None, microsecond=None, tzinfo=True):
        return type(self)(
            self.hour if hour is None else hour, self.minute if minute is None else minute,
            self.second if second is None else second,
            self.microsecond if microsecond is None else microsecond,
            self.tzinfo if tzinfo is True else tzinfo)

    __replace__ = replace

    def __repr__(self):
        parts = [self.hour, self.minute]
        if self.second or self.microsecond:
            parts.append(self.second)
        if self.microsecond:
            parts.append(self.microsecond)
        zone = '' if self.tzinfo is None else f', tzinfo={self.tzinfo!r}'
        return f"datetime.time({', '.join(map(str, parts))}{zone})"


_time_class = time


class datetime(date):
    def __init__(self, year, month, day, hour=0, minute=0, second=0, microsecond=0, tzinfo=None, *, fold=0):
        super().__init__(year, month, day)
        _check_time(hour, minute, second, microsecond)
        self.hour, self.minute, self.second = hour, minute, second
        self.microsecond, self.tzinfo, self.fold = microsecond, tzinfo, fold

    @classmethod
    def now(cls, tz=None):
        return cls.fromtimestamp(_time.time(), tz)

    @classmethod
    def today(cls):
        return cls.now()

    @classmethod
    def utcnow(cls):
        return cls.now()

    @classmethod
    def fromtimestamp(cls, timestamp, tz=None):
        microseconds = round(timestamp * 1000000)
        result = cls(1970, 1, 1) + timedelta(microseconds=microseconds)
        if tz is not None:
            result = tz.fromutc(result.replace(tzinfo=tz))
        return result

    @classmethod
    def utcfromtimestamp(cls, timestamp):
        return cls.fromtimestamp(timestamp)

    @classmethod
    def combine(cls, date, time, tzinfo=True):
        zone = time.tzinfo if tzinfo is True else tzinfo
        return cls(date.year, date.month, date.day, time.hour, time.minute, time.second, time.microsecond, zone)

    @classmethod
    def fromisoformat(cls, date_string):
        try:
            length = 10 if '-' in date_string[:5] else 8
            day = date.fromisoformat(date_string[:length])
            rest = date_string[length + 1:]
            if not rest and len(date_string) > length:
                raise ValueError
            return cls(day.year, day.month, day.day, *(_read_time(rest) if rest else ()))
        except ValueError as error:
            if 'must be in' in str(error):
                raise
            raise ValueError(f'Invalid isoformat string: {date_string!r}') from None

    @classmethod
    def strptime(cls, date_string, format):
        parts = _time._parse(date_string, format)
        zone = parts.pop('zone')
        return cls(**parts, tzinfo=_read_offset(zone) if zone else None)

    def date(self):
        return date(self._year, self._month, self._day)

    def time(self):
        return _time_class(self.hour, self.minute, self.second, self.microsecond)

    def timetz(self):
        return _time_class(self.hour, self.minute, self.second, self.microsecond, self.tzinfo)

    def utcoffset(self):
        return None if self.tzinfo is None else self.tzinfo.utcoffset(self)

    def tzname(self):
        return None if self.tzinfo is None else self.tzinfo.tzname(self)

    def dst(self):
        return None if self.tzinfo is None else self.tzinfo.dst(self)

    def _since(self):
        """The time since the first day of the calendar."""
        return timedelta(self.toordinal(), self.second, self.microsecond, 0, self.minute, self.hour)

    def _key(self):
        return self._since() - (self.utcoffset() or timedelta(0))

    __hash__ = _Compared.__hash__

    def timestamp(self):
        return (self._key() - timedelta(719163)).total_seconds()

    def astimezone(self, tz=None):
        tz = tz or timezone.utc
        utc = (self - (self.utcoffset() or timedelta(0))).replace(tzinfo=tz)
        return tz.fromutc(utc)

    def timetuple(self):
        t = super().timetuple()
        return _time.struct_time((*t[:3], self.hour, self.minute, self.second, *t[6:]))

    utctimetuple = timetuple

    def isoformat(self, sep='T', timespec='auto'):
        return super().isoformat() + sep + _time_text(self, timespec)

    def __str__(self):
        return self.isoformat(' ')

    def strftime(self, format):
        zone = _offset_text(self.utcoffset(), '')
        return _time._format(format, self.timetuple(), self.microsecond, zone, self.tzname() or '')

    def replace(self, year=None, month=None, day=None, hour=None, minute=None, second=None,
                microsecond=None, tzinfo=True, *, fold=None):
        return type(self)(
            year or self._year, month or self._month, day or self._day,
            self.hour if hour is None else hour, self.minute if minute is None else minute,
            self.second if second is None else second,
            self.microsecond if microsecond is None else microsecond,
            self.tzinfo if tzinfo is True else tzinfo)

    __replace__ = replace

    def __add__(self, other):
        if not isinstance(other, timedelta):
            return NotImplemented
        since = self._since() + other
        if not 1 <= since.days <= 3652059:
            raise OverflowError('date value out of range')
        day = date.fromordinal(since.days)
        minutes, second = divmod(since.seconds, 60)
        return type(self)(day.year, day.month, day.day, minutes // 60, minutes % 60, second,
                          since.microseconds, self.tzinfo)

    __radd__ = __add__

    def __sub__(self, other):
        if isinstance(other, timedelta):
            return self + -other
        if not isinstance(other, datetime):
            return NotImplemented
        if (self.tzinfo is None) != (other.tzinfo is None):
            raise TypeError("can't subtract offset-naive and offset-aware datetimes")
        return self._key() - other._key()

    def __repr__(self):
        parts = [self._year, self._month, self._day, self.hour, self.minute]
        if self.second or self.microsecond:
            parts.append(self.second)
        if self.microsecond:
            parts.append(self.microsecond)
        zone = '' if self.tzinfo is None else f', tzinfo={self.tzinfo!r}'
        return f"datetime.datetime({', '.join(map(str, parts))}{zone})"


date.min, date.max, date.resolution = date(1, 1, 1), date(9999, 12, 31), timedelta(1)
time.min, time.max = time(0, 0), time(23, 59, 59, 999999)
datetime.min, datetime.max = datetime(1, 1, 1), datetime(9999, 12, 31, 23, 59, 59, 999999)

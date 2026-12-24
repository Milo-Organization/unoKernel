"""Months as texts."""

import datetime as _datetime

MONDAY, TUESDAY, WEDNESDAY, THURSDAY, FRIDAY, SATURDAY, SUNDAY = range(7)
day_name = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
day_abbr = [name[:3] for name in day_name]
month_name = ['', 'January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September',
              'October', 'November', 'December']
month_abbr = [name[:3] for name in month_name]
_first = 0


def isleap(year):
    return year % 4 == 0 and (year % 100 != 0 or year % 400 == 0)


def leapdays(y1, y2):
    y1, y2 = y1 - 1, y2 - 1
    return (y2 // 4 - y1 // 4) - (y2 // 100 - y1 // 100) + (y2 // 400 - y1 // 400)


def weekday(year, month, day):
    return _datetime.date(year, month, day).weekday()


def monthrange(year, month):
    if not 1 <= month <= 12:
        raise ValueError(f'bad month number {month}; must be 1-12')
    return weekday(year, month, 1), _datetime._days_in(year, month)


def timegm(tuple):
    return (_datetime.date(*tuple[:3]).toordinal() - 719163) * 86400 + tuple[3] * 3600 + tuple[4] * 60 + tuple[5]


class Calendar:
    def __init__(self, firstweekday=0):
        self.firstweekday = firstweekday

    def iterweekdays(self):
        for one in range(self.firstweekday, self.firstweekday + 7):
            yield one % 7

    def itermonthdays(self, year, month):
        first, count = monthrange(year, month)
        before = (first - self.firstweekday) % 7
        yield from [0] * before
        yield from range(1, count + 1)
        yield from [0] * (-(before + count) % 7)

    def itermonthdates(self, year, month):
        first = _datetime.date(year, month, 1)
        first -= _datetime.timedelta((first.weekday() - self.firstweekday) % 7)
        days = len(list(self.itermonthdays(year, month)))
        for place in range(days):
            yield first + _datetime.timedelta(place)

    def monthdayscalendar(self, year, month):
        days = list(self.itermonthdays(year, month))
        return [days[at:at + 7] for at in range(0, len(days), 7)]

    def monthdatescalendar(self, year, month):
        days = list(self.itermonthdates(year, month))
        return [days[at:at + 7] for at in range(0, len(days), 7)]


class TextCalendar(Calendar):
    def formatweekheader(self, width):
        names = day_name if width >= 9 else day_abbr
        return ' '.join([names[one][:width].center(width) for one in self.iterweekdays()])

    def _weeks(self, year, month, width):
        return [' '.join([(str(day) if day else '').rjust(2).center(width) for day in week])
                for week in self.monthdayscalendar(year, month)]

    def formatmonth(self, theyear, themonth, w=0, l=0):
        w, l = max(2, w), max(1, l)
        title = f'{month_name[themonth]} {theyear}'.center(7 * (w + 1) - 1).rstrip()
        lines = [title, self.formatweekheader(w).rstrip()]
        lines += [week.rstrip() for week in self._weeks(theyear, themonth, w)]
        return ('\n' * l).join(lines) + '\n' * l

    def prmonth(self, theyear, themonth, w=0, l=0):
        print(self.formatmonth(theyear, themonth, w, l), end='')

    def formatyear(self, theyear, w=2, l=1, c=6, m=3):
        width = (w + 1) * 7 - 1
        between = ' ' * c

        def line(parts):
            return between.join([part.center(width) for part in parts]).rstrip()
        lines = [str(theyear).center(width * m + c * (m - 1)).rstrip()]
        for start in range(1, 13, m):
            months = range(start, min(start + m, 13))
            lines += ['', line([month_name[one] for one in months])]
            lines.append(line([self.formatweekheader(w)] * len(months)))
            all = [self._weeks(theyear, one, w) for one in months]
            for place in range(max(map(len, all))):
                lines.append(line([weeks[place] if place < len(weeks) else '' for weeks in all]))
        return '\n'.join(lines) + '\n'

    def pryear(self, theyear, w=0, l=0, c=6, m=3):
        print(self.formatyear(theyear, max(2, w), l, c, m), end='')


_own = TextCalendar()


def setfirstweekday(firstweekday):
    _own.firstweekday = firstweekday


def firstweekday():
    return _own.firstweekday


monthcalendar = _own.monthdayscalendar
month = _own.formatmonth
prmonth = _own.prmonth
calendar = _own.formatyear
prcal = _own.pryear
weekheader = _own.formatweekheader

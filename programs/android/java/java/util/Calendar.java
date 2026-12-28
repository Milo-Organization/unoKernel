package java.util;

public abstract class Calendar implements Comparable<Calendar>, Cloneable, java.io.Serializable {
    public static final int ERA = 0;
    public static final int YEAR = 1;
    public static final int MONTH = 2;
    public static final int WEEK_OF_YEAR = 3;
    public static final int WEEK_OF_MONTH = 4;
    public static final int DATE = 5;
    public static final int DAY_OF_MONTH = 5;
    public static final int DAY_OF_YEAR = 6;
    public static final int DAY_OF_WEEK = 7;
    public static final int DAY_OF_WEEK_IN_MONTH = 8;
    public static final int AM_PM = 9;
    public static final int HOUR = 10;
    public static final int HOUR_OF_DAY = 11;
    public static final int MINUTE = 12;
    public static final int SECOND = 13;
    public static final int MILLISECOND = 14;
    public static final int ZONE_OFFSET = 15;
    public static final int DST_OFFSET = 16;
    public static final int FIELD_COUNT = 17;
    public static final int SUNDAY = 1;
    public static final int MONDAY = 2;
    public static final int TUESDAY = 3;
    public static final int WEDNESDAY = 4;
    public static final int THURSDAY = 5;
    public static final int FRIDAY = 6;
    public static final int SATURDAY = 7;
    public static final int JANUARY = 0;
    public static final int FEBRUARY = 1;
    public static final int MARCH = 2;
    public static final int APRIL = 3;
    public static final int MAY = 4;
    public static final int JUNE = 5;
    public static final int JULY = 6;
    public static final int AUGUST = 7;
    public static final int SEPTEMBER = 8;
    public static final int OCTOBER = 9;
    public static final int NOVEMBER = 10;
    public static final int DECEMBER = 11;
    public static final int AM = 0;
    public static final int PM = 1;
    public static final int SHORT = 1;
    public static final int LONG = 2;

    private static final int DAY = 86400000;

    private TimeZone zone;
    /** The time where the calendar is, in milliseconds since the start of 1970. */
    private long local;
    private int firstDay = SUNDAY;

    protected Calendar(TimeZone zone) {
        this.zone = zone;
        setTimeInMillis(System.currentTimeMillis());
    }

    public static Calendar getInstance() {
        return new GregorianCalendar();
    }

    public static Calendar getInstance(TimeZone zone) {
        return new GregorianCalendar(zone);
    }

    public static Calendar getInstance(Locale locale) {
        return new GregorianCalendar();
    }

    public static Calendar getInstance(TimeZone zone, Locale locale) {
        return new GregorianCalendar(zone);
    }

    /** How many days the first of a month is after the start of 1970. */
    static long days(int year, int month) {
        long months = year * 12L + month;
        // The year starts in March here, so that the day in February comes last.
        long years = Math.floorDiv(months - 2, 12L);
        long rest = Math.floorMod(months - 2, 12L);
        return years * 365 + Math.floorDiv(years, 4L) - Math.floorDiv(years, 100L) + Math.floorDiv(years, 400L)
                + (rest * 153 + 2) / 5 - 719468;
    }

    /** The year, month and day of a day. */
    private int[] date() {
        long day = Math.floorDiv(local, (long) DAY) + 719468;
        long era = Math.floorDiv(day, 146097L);
        long rest = day - era * 146097;
        long years = (rest - rest / 1460 + rest / 36524 - rest / 146096) / 365;
        long left = rest - (years * 365 + years / 4 - years / 100);
        long month = (left * 5 + 2) / 153;
        int real = (int) (month < 10 ? month + 2 : month - 10);
        int year = (int) (years + era * 400 + (real < 2 ? 1 : 0));
        return new int[] {year, real, (int) (left - (month * 153 + 2) / 5) + 1};
    }

    public int get(int field) {
        int time = (int) Math.floorMod(local, (long) DAY);
        int[] date = date();
        long day = Math.floorDiv(local, (long) DAY);
        switch (field) {
            case ERA:
                return 1;
            case YEAR:
                return date[0];
            case MONTH:
                return date[1];
            case DAY_OF_MONTH:
                return date[2];
            case DAY_OF_YEAR:
                return (int) (day - days(date[0], 0)) + 1;
            case DAY_OF_WEEK:
                return (int) Math.floorMod(day + 4, 7L) + 1;
            case DAY_OF_WEEK_IN_MONTH:
                return (date[2] - 1) / 7 + 1;
            case WEEK_OF_YEAR: {
                int first = (int) Math.floorMod(days(date[0], 0) + 4 - (firstDay - 1), 7L);
                return (get(DAY_OF_YEAR) - 1 + first) / 7 + 1;
            }
            case WEEK_OF_MONTH: {
                int first = (int) Math.floorMod(days(date[0], date[1]) + 4 - (firstDay - 1), 7L);
                return (date[2] - 1 + first) / 7 + 1;
            }
            case AM_PM:
                return time / (DAY / 2);
            case HOUR:
                return time / 3600000 % 12;
            case HOUR_OF_DAY:
                return time / 3600000;
            case MINUTE:
                return time / 60000 % 60;
            case SECOND:
                return time / 1000 % 60;
            case MILLISECOND:
                return time % 1000;
            case ZONE_OFFSET:
                return zone.getRawOffset();
            default:
                return 0;
        }
    }

    private static int length(int year, int month) {
        return (int) (days(year, month + 1) - days(year, month));
    }

    /** Days beyond the end of a month become the last one. */
    private void setMonth(long months, int day) {
        int year = (int) Math.floorDiv(months, 12L);
        int month = (int) Math.floorMod(months, 12L);
        int real = Math.min(day, length(year, month));
        local = (days(year, month) + real - 1) * DAY + Math.floorMod(local, (long) DAY);
    }

    public void set(int field, int value) {
        int[] date = date();
        if (field == YEAR) {
            setMonth(value * 12L + date[1], date[2]);
        } else if (field == MONTH) {
            setMonth(date[0] * 12L + value, date[2]);
        } else {
            add(field == HOUR_OF_DAY || field == HOUR ? HOUR : field, value - get(field));
        }
    }

    public final void set(int year, int month, int day) {
        setMonth(year * 12L + month, 1);
        local += (day - 1L) * DAY;
    }

    public final void set(int year, int month, int day, int hour, int minute) {
        set(year, month, day);
        set(HOUR_OF_DAY, hour);
        set(MINUTE, minute);
    }

    public final void set(int year, int month, int day, int hour, int minute, int second) {
        set(year, month, day, hour, minute);
        set(SECOND, second);
    }

    public void add(int field, int amount) {
        int[] date = date();
        switch (field) {
            case YEAR:
                setMonth((date[0] + (long) amount) * 12 + date[1], date[2]);
                break;
            case MONTH:
                setMonth(date[0] * 12L + date[1] + amount, date[2]);
                break;
            case WEEK_OF_YEAR:
            case WEEK_OF_MONTH:
            case DAY_OF_WEEK_IN_MONTH:
                local += amount * 7L * DAY;
                break;
            case DAY_OF_MONTH:
            case DAY_OF_YEAR:
            case DAY_OF_WEEK:
                local += (long) amount * DAY;
                break;
            case AM_PM:
                local += amount * (DAY / 2L);
                break;
            case HOUR:
            case HOUR_OF_DAY:
                local += amount * 3600000L;
                break;
            case MINUTE:
                local += amount * 60000L;
                break;
            case SECOND:
                local += amount * 1000L;
                break;
            case MILLISECOND:
                local += amount;
                break;
            default:
                throw new IllegalArgumentException("field " + field);
        }
    }

    public void roll(int field, int amount) {
        add(field, amount);
    }

    public final void clear() {
        local = 0;
    }

    public final void clear(int field) {
        set(field, field == DAY_OF_MONTH ? 1 : field == YEAR ? 1970 : 0);
    }

    public int getActualMaximum(int field) {
        int[] date = date();
        switch (field) {
            case DAY_OF_MONTH:
                return length(date[0], date[1]);
            case DAY_OF_YEAR:
                return (int) (days(date[0] + 1, 0) - days(date[0], 0));
            default:
                return getMaximum(field);
        }
    }

    public int getActualMinimum(int field) {
        return getMinimum(field);
    }

    public int getMaximum(int field) {
        int[] most = {1, 292278994, 11, 53, 6, 31, 366, 7, 6, 1, 11, 23, 59, 59, 999, 50400000, 7200000};
        return most[field];
    }

    public int getMinimum(int field) {
        return field == YEAR || (field >= WEEK_OF_YEAR && field <= DAY_OF_WEEK_IN_MONTH) ? 1 : 0;
    }

    public final Date getTime() {
        return new Date(getTimeInMillis());
    }

    public final void setTime(Date date) {
        setTimeInMillis(date.getTime());
    }

    public long getTimeInMillis() {
        return local - zone.getRawOffset();
    }

    public void setTimeInMillis(long time) {
        local = time + zone.getOffset(time);
    }

    public TimeZone getTimeZone() {
        return zone;
    }

    public void setTimeZone(TimeZone zone) {
        long time = getTimeInMillis();
        this.zone = zone;
        setTimeInMillis(time);
    }

    public int getFirstDayOfWeek() {
        return firstDay;
    }

    public void setFirstDayOfWeek(int day) {
        firstDay = day;
    }

    public void setMinimalDaysInFirstWeek(int days) {
    }

    public void setLenient(boolean isLenient) {
    }

    public String getDisplayName(int field, int style, Locale locale) {
        String pattern = field == MONTH ? "MMM" : field == DAY_OF_WEEK ? "EEE" : field == AM_PM ? "a" : null;
        if (pattern == null) {
            return null;
        }
        java.text.SimpleDateFormat format = new java.text.SimpleDateFormat(
                style == LONG && field != AM_PM ? pattern + pattern.charAt(0) : pattern, locale);
        format.setTimeZone(zone);
        return format.format(getTime());
    }

    public boolean before(Object other) {
        return other instanceof Calendar && compareTo((Calendar) other) < 0;
    }

    public boolean after(Object other) {
        return other instanceof Calendar && compareTo((Calendar) other) > 0;
    }

    @Override
    public int compareTo(Calendar other) {
        return Long.compare(getTimeInMillis(), other.getTimeInMillis());
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Calendar && compareTo((Calendar) other) == 0;
    }

    @Override
    public int hashCode() {
        return Long.hashCode(getTimeInMillis());
    }

    @Override
    public Object clone() {
        try {
            return super.clone();
        } catch (CloneNotSupportedException error) {
            throw new IllegalStateException(error);
        }
    }

    @Override
    public String toString() {
        return "Calendar[" + getTime() + "]";
    }
}

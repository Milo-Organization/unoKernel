package java.text;

import java.util.Calendar;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

public abstract class DateFormat extends Format {
    public static final int FULL = 0;
    public static final int LONG = 1;
    public static final int MEDIUM = 2;
    public static final int SHORT = 3;
    public static final int DEFAULT = 2;
    private static final String[] DATES = {"EEEE, MMMM d, yyyy", "MMMM d, yyyy", "MMM d, yyyy", "M/d/yy"};
    private static final String[] TIMES = {"h:mm:ss a z", "h:mm:ss a z", "h:mm:ss a", "h:mm a"};

    protected Calendar calendar = Calendar.getInstance();

    public static DateFormat getDateInstance() {
        return getDateInstance(DEFAULT);
    }

    public static DateFormat getDateInstance(int style) {
        return new SimpleDateFormat(DATES[style]);
    }

    public static DateFormat getDateInstance(int style, Locale locale) {
        return getDateInstance(style);
    }

    public static DateFormat getTimeInstance() {
        return getTimeInstance(DEFAULT);
    }

    public static DateFormat getTimeInstance(int style) {
        return new SimpleDateFormat(TIMES[style]);
    }

    public static DateFormat getTimeInstance(int style, Locale locale) {
        return getTimeInstance(style);
    }

    public static DateFormat getDateTimeInstance() {
        return getDateTimeInstance(DEFAULT, DEFAULT);
    }

    public static DateFormat getDateTimeInstance(int date, int time) {
        return new SimpleDateFormat(DATES[date] + " " + TIMES[time]);
    }

    public static DateFormat getDateTimeInstance(int date, int time, Locale locale) {
        return getDateTimeInstance(date, time);
    }

    public final String format(Date date) {
        return format(date, new StringBuffer(), null).toString();
    }

    @Override
    public StringBuffer format(Object value, StringBuffer to, FieldPosition place) {
        return format(value instanceof Number ? new Date(((Number) value).longValue()) : (Date) value, to, place);
    }

    public abstract StringBuffer format(Date date, StringBuffer to, FieldPosition place);

    public abstract Date parse(String text, ParsePosition place);

    public Date parse(String text) throws ParseException {
        ParsePosition place = new ParsePosition(0);
        Date date = parse(text, place);
        if (date == null) {
            throw new ParseException("Unparseable date: \"" + text + "\"", place.getErrorIndex());
        }
        return date;
    }

    public void setTimeZone(TimeZone zone) {
        calendar.setTimeZone(zone);
    }

    public TimeZone getTimeZone() {
        return calendar.getTimeZone();
    }

    public void setCalendar(Calendar calendar) {
        this.calendar = calendar;
    }

    public Calendar getCalendar() {
        return calendar;
    }

    public void setLenient(boolean isLenient) {
    }
}

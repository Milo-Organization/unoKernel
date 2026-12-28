package java.util;

public class GregorianCalendar extends Calendar {
    public GregorianCalendar() {
        super(TimeZone.getDefault());
    }

    public GregorianCalendar(TimeZone zone) {
        super(zone);
    }

    public GregorianCalendar(int year, int month, int day) {
        this(year, month, day, 0, 0, 0);
    }

    public GregorianCalendar(int year, int month, int day, int hour, int minute) {
        this(year, month, day, hour, minute, 0);
    }

    public GregorianCalendar(int year, int month, int day, int hour, int minute, int second) {
        this();
        clear();
        set(year, month, day, hour, minute, second);
    }

    public boolean isLeapYear(int year) {
        return year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    }
}

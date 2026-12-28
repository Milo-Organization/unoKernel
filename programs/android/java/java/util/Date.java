package java.util;

public class Date implements Comparable<Date>, Cloneable, java.io.Serializable {
    private long time;

    public Date() {
        this(System.currentTimeMillis());
    }

    public Date(long time) {
        this.time = time;
    }

    public Date(int year, int month, int day) {
        this(new GregorianCalendar(year + 1900, month, day).getTimeInMillis());
    }

    public long getTime() {
        return time;
    }

    public void setTime(long time) {
        this.time = time;
    }

    private int field(int field) {
        Calendar calendar = Calendar.getInstance();
        calendar.setTimeInMillis(time);
        return calendar.get(field);
    }

    public int getYear() {
        return field(Calendar.YEAR) - 1900;
    }

    public int getMonth() {
        return field(Calendar.MONTH);
    }

    public int getDate() {
        return field(Calendar.DAY_OF_MONTH);
    }

    public int getDay() {
        return field(Calendar.DAY_OF_WEEK) - 1;
    }

    public int getHours() {
        return field(Calendar.HOUR_OF_DAY);
    }

    public int getMinutes() {
        return field(Calendar.MINUTE);
    }

    public int getSeconds() {
        return field(Calendar.SECOND);
    }

    public boolean before(Date other) {
        return time < other.time;
    }

    public boolean after(Date other) {
        return time > other.time;
    }

    @Override
    public int compareTo(Date other) {
        return Long.compare(time, other.time);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Date && ((Date) other).time == time;
    }

    @Override
    public int hashCode() {
        return Long.hashCode(time);
    }

    @Override
    public Object clone() {
        return new Date(time);
    }

    @Override
    public String toString() {
        return new java.text.SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy", Locale.US).format(this);
    }
}

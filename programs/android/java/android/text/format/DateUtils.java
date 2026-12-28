package android.text.format;

import android.content.Context;
import java.util.Calendar;
import java.util.Date;

public class DateUtils {
    public static final long SECOND_IN_MILLIS = 1000;
    public static final long MINUTE_IN_MILLIS = 60 * SECOND_IN_MILLIS;
    public static final long HOUR_IN_MILLIS = 60 * MINUTE_IN_MILLIS;
    public static final long DAY_IN_MILLIS = 24 * HOUR_IN_MILLIS;
    public static final long WEEK_IN_MILLIS = 7 * DAY_IN_MILLIS;
    public static final int FORMAT_SHOW_TIME = 0x1;
    public static final int FORMAT_SHOW_WEEKDAY = 0x2;
    public static final int FORMAT_SHOW_YEAR = 0x4;
    public static final int FORMAT_NO_YEAR = 0x8;
    public static final int FORMAT_SHOW_DATE = 0x10;
    public static final int FORMAT_NO_MONTH_DAY = 0x20;
    public static final int FORMAT_ABBREV_WEEKDAY = 0x8000;
    public static final int FORMAT_ABBREV_MONTH = 0x10000;
    public static final int FORMAT_NUMERIC_DATE = 0x20000;
    public static final int FORMAT_ABBREV_RELATIVE = 0x40000;
    public static final int FORMAT_ABBREV_ALL = 0x80000;

    public static boolean isToday(long time) {
        Calendar one = Calendar.getInstance();
        Calendar two = Calendar.getInstance();
        two.setTime(new Date(time));
        return one.get(Calendar.YEAR) == two.get(Calendar.YEAR) && one.get(Calendar.DAY_OF_YEAR) == two.get(
                Calendar.DAY_OF_YEAR);
    }

    public static String formatElapsedTime(long seconds) {
        long hours = seconds / 3600;
        String rest = String.format("%02d:%02d", seconds / 60 % 60, seconds % 60);
        return hours > 0 ? hours + ":" + rest : rest;
    }

    public static String formatElapsedTime(StringBuilder builder, long seconds) {
        return formatElapsedTime(seconds);
    }

    public static String formatDateTime(Context context, long time, int flags) {
        String pattern = "";
        if ((flags & FORMAT_SHOW_WEEKDAY) != 0) {
            pattern += (flags & FORMAT_ABBREV_WEEKDAY) != 0 ? "E" : "EEEE";
        }
        boolean showsTime = (flags & FORMAT_SHOW_TIME) != 0;
        if ((flags & FORMAT_SHOW_DATE) != 0 || !showsTime && pattern.isEmpty()) {
            pattern += (flags & (FORMAT_ABBREV_MONTH | FORMAT_ABBREV_ALL)) != 0 ? "MMMd" : "MMMMd";
            pattern += (flags & FORMAT_SHOW_YEAR) != 0 ? "y" : "";
        }
        return DateFormat.format(DateFormat.getBestDateTimePattern(null, pattern + (showsTime ? "j" : "")), time)
                .toString();
    }

    public static CharSequence getRelativeTimeSpanString(long time) {
        return getRelativeTimeSpanString(time, System.currentTimeMillis(), MINUTE_IN_MILLIS);
    }

    public static CharSequence getRelativeTimeSpanString(long time, long now, long least) {
        return getRelativeTimeSpanString(time, now, least, 0);
    }

    public static CharSequence getRelativeTimeSpanString(long time, long now, long least, int flags) {
        long distance = Math.abs(now - time);
        String unit;
        long count;
        if (distance < MINUTE_IN_MILLIS && least < MINUTE_IN_MILLIS) {
            count = distance / SECOND_IN_MILLIS;
            unit = "second";
        } else if (distance < HOUR_IN_MILLIS && least < HOUR_IN_MILLIS) {
            count = distance / MINUTE_IN_MILLIS;
            unit = "minute";
        } else if (distance < DAY_IN_MILLIS && least < DAY_IN_MILLIS) {
            count = distance / HOUR_IN_MILLIS;
            unit = "hour";
        } else if (distance < WEEK_IN_MILLIS) {
            count = distance / DAY_IN_MILLIS;
            unit = "day";
            if (count < 2) {
                return count == 0 ? "Today" : now >= time ? "Yesterday" : "Tomorrow";
            }
        } else {
            return formatDateTime(null, time, FORMAT_SHOW_DATE | FORMAT_SHOW_YEAR);
        }
        String text = count + " " + unit + (count == 1 ? "" : "s");
        return now >= time ? text + " ago" : "In " + text;
    }

    public static String formatDateRange(Context context, long start, long end, int flags) {
        return formatDateTime(context, start, flags) + " \u2013 " + formatDateTime(context, end, flags);
    }
}

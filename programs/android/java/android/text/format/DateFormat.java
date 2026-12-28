package android.text.format;

import android.content.Context;
import java.text.SimpleDateFormat;
import java.util.Calendar;
import java.util.Date;
import java.util.Locale;

public class DateFormat {
    public static boolean is24HourFormat(Context context) {
        String country = Locale.getDefault().getCountry();
        return !country.equals("US") && !country.equals("CA") && !country.equals("AU") && !country.equals("IN");
    }

    public static String getBestDateTimePattern(Locale locale, String parts) {
        boolean hasTime = parts.indexOf('H') >= 0 || parts.indexOf('h') >= 0 || parts.indexOf('j') >= 0;
        boolean hasDay = parts.indexOf('d') >= 0;
        boolean hasYear = parts.indexOf('y') >= 0;
        String month = parts.contains("MMMM") ? "MMMM" : "MMM";
        String day = parts.contains("EEEE") ? "EEEE, " : parts.contains("E") ? "EEE, " : "";
        String date = parts.indexOf('M') >= 0 ? day + month + (hasDay ? " d" : "") + (hasYear ? ", yyyy" : "")
                : hasYear ? "yyyy" : hasDay ? "d" : "";
        String time = !hasTime ? "" : is24HourFormat(null) || parts.indexOf('H') >= 0 ? "HH:mm" : "h:mm a";
        return date.isEmpty() ? time : time.isEmpty() ? date : date + ", " + time;
    }

    public static java.text.DateFormat getTimeFormat(Context context) {
        return new SimpleDateFormat(is24HourFormat(context) ? "HH:mm" : "h:mm a");
    }

    public static java.text.DateFormat getDateFormat(Context context) {
        return new SimpleDateFormat(is24HourFormat(context) ? "dd.MM.yyyy" : "M/d/yyyy");
    }

    public static java.text.DateFormat getMediumDateFormat(Context context) {
        return new SimpleDateFormat("MMM d, yyyy");
    }

    public static java.text.DateFormat getLongDateFormat(Context context) {
        return new SimpleDateFormat("MMMM d, yyyy");
    }

    public static CharSequence format(CharSequence pattern, long time) {
        return format(pattern, new Date(time));
    }

    public static CharSequence format(CharSequence pattern, Date date) {
        return new SimpleDateFormat(pattern.toString().replace("aa", "a").replace("kk", "HH")).format(date);
    }

    public static CharSequence format(CharSequence pattern, Calendar date) {
        return format(pattern, date.getTime());
    }
}

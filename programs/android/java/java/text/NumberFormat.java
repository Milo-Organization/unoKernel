package java.text;

import java.util.Locale;

public abstract class NumberFormat extends Format {
    int least;
    int most = 3;
    int leastWhole = 1;
    boolean isGrouped = true;

    public static NumberFormat getInstance() {
        return new DecimalFormat("#,##0.###");
    }

    public static NumberFormat getInstance(Locale locale) {
        return getInstance();
    }

    public static NumberFormat getNumberInstance() {
        return getInstance();
    }

    public static NumberFormat getNumberInstance(Locale locale) {
        return getInstance();
    }

    public static NumberFormat getIntegerInstance() {
        return new DecimalFormat("#,##0");
    }

    public static NumberFormat getPercentInstance() {
        return new DecimalFormat("#,##0%");
    }

    public static NumberFormat getPercentInstance(Locale locale) {
        return getPercentInstance();
    }

    public static NumberFormat getCurrencyInstance() {
        return new DecimalFormat("$#,##0.00");
    }

    public static NumberFormat getCurrencyInstance(Locale locale) {
        return getCurrencyInstance();
    }

    public final String format(double value) {
        return format((Object) value, new StringBuffer(), null).toString();
    }

    public final String format(long value) {
        return format((Object) value, new StringBuffer(), null).toString();
    }

    public Number parse(String text) throws ParseException {
        try {
            String plain = text.trim().replace(",", "");
            return plain.indexOf('.') < 0 ? (Number) Long.valueOf(plain) : (Number) Double.valueOf(plain);
        } catch (NumberFormatException error) {
            throw new ParseException("Unparseable number: \"" + text + "\"", 0);
        }
    }

    public void setMinimumFractionDigits(int count) {
        least = count;
        most = Math.max(most, count);
    }

    public void setMaximumFractionDigits(int count) {
        most = count;
        least = Math.min(least, count);
    }

    public void setMinimumIntegerDigits(int count) {
        leastWhole = count;
    }

    public void setMaximumIntegerDigits(int count) {
    }

    public void setGroupingUsed(boolean isGrouped) {
        this.isGrouped = isGrouped;
    }

    public void setRoundingMode(java.math.RoundingMode mode) {
    }
}

package java.util;

/** Puts values into a text with places like %d and %.2f. */
public final class Formatter implements java.io.Closeable {
    private final StringBuilder text;

    public Formatter() {
        this(new StringBuilder());
    }

    public Formatter(Locale locale) {
        this();
    }

    public Formatter(StringBuilder text) {
        this.text = text;
    }

    public Formatter(StringBuilder text, Locale locale) {
        this(text);
    }

    /** A number with a fixed count of digits behind the point, or with an exponent. */
    static native String number(double value, int digits, boolean hasExponent);

    private static IllegalFormatException wrong(String message) {
        return new IllegalFormatException(message);
    }

    public Formatter format(String pattern, Object... values) {
        int next = 0;
        int last = 0;
        for (int i = 0; i < pattern.length(); i++) {
            char letter = pattern.charAt(i);
            if (letter != '%') {
                text.append(letter);
                continue;
            }
            int start = ++i;
            while (i < pattern.length() && Character.isDigit(pattern.charAt(i))) {
                i++;
            }
            int index = -1;
            if (i < pattern.length() && pattern.charAt(i) == '$') {
                index = Integer.parseInt(pattern.substring(start, i)) - 1;
                start = ++i;
            } else {
                i = start;
            }
            while (i < pattern.length() && "-#+ 0,(<".indexOf(pattern.charAt(i)) >= 0) {
                i++;
            }
            String flags = pattern.substring(start, i);
            int width = 0;
            while (i < pattern.length() && Character.isDigit(pattern.charAt(i))) {
                width = width * 10 + pattern.charAt(i++) - '0';
            }
            int digits = -1;
            if (i < pattern.length() && pattern.charAt(i) == '.') {
                digits = 0;
                while (++i < pattern.length() && Character.isDigit(pattern.charAt(i))) {
                    digits = digits * 10 + pattern.charAt(i) - '0';
                }
            }
            if (i >= pattern.length()) {
                throw wrong("Conversion = '%'");
            }
            char kind = pattern.charAt(i);
            if (kind == 'n') {
                text.append('\n');
                continue;
            }
            if (kind == '%') {
                pad("%", flags, width);
                continue;
            }
            int place = flags.indexOf('<') >= 0 ? last : index >= 0 ? index : next++;
            if (values == null ? place > 0 : place >= values.length) {
                throw wrong("Format specifier '%" + pattern.substring(start, i + 1) + "'");
            }
            last = place;
            Object value = values == null ? null : values[place];
            if (kind == 't' || kind == 'T') {
                pad(date(value, pattern.charAt(++i)), flags, width);
                continue;
            }
            String result = convert(value, Character.toLowerCase(kind), flags, width, digits);
            pad(Character.isUpperCase(kind) ? result.toUpperCase() : result, flags, width);
        }
        return this;
    }

    public Formatter format(Locale locale, String pattern, Object... values) {
        return format(pattern, values);
    }

    private void pad(String result, String flags, int width) {
        boolean isLeft = flags.indexOf('-') >= 0;
        text.append(isLeft ? result : "");
        for (int i = result.length(); i < width; i++) {
            text.append(' ');
        }
        text.append(isLeft ? "" : result);
    }

    private static String date(Object value, char kind) {
        Date date = value instanceof Calendar ? ((Calendar) value).getTime()
                : value instanceof Date ? (Date) value : new Date((Long) value);
        String letters = "YmdeHIMSLpBbAayjRTDF";
        String[] patterns = {"yyyy", "MM", "dd", "d", "HH", "hh", "mm", "ss", "SSS", "a", "MMMM", "MMM", "EEEE",
            "EEE", "yy", "DDD", "HH:mm", "HH:mm:ss", "MM/dd/yy", "yyyy-MM-dd"};
        int place = letters.indexOf(kind);
        if (place < 0) {
            throw wrong("Conversion = 't" + kind + "'");
        }
        return new java.text.SimpleDateFormat(patterns[place]).format(date);
    }

    private static String convert(Object value, char kind, String flags, int width, int digits) {
        if (kind == 'b') {
            return cut(value instanceof Boolean ? value.toString() : String.valueOf(value != null), digits);
        }
        if (value == null || kind == 's') {
            return cut(String.valueOf(value), digits);
        }
        switch (kind) {
            case 'c':
                return value instanceof Character ? value.toString()
                        : new String(Character.toChars(((Number) value).intValue()));
            case 'h':
                return Integer.toHexString(value.hashCode());
            case 'd':
                if (!(value instanceof Number) || value instanceof Double || value instanceof Float) {
                    throw wrong("d != " + value.getClass().getName());
                }
                String number = value.toString();
                boolean isBelow = number.startsWith("-");
                return sign(isBelow ? number.substring(1) : number, isBelow, flags, width);
            case 'x':
            case 'o':
                String text;
                if (value instanceof Long) {
                    text = kind == 'x' ? Long.toHexString((Long) value) : Long.toOctalString((Long) value);
                } else {
                    int own = ((Number) value).intValue();
                    own &= value instanceof Byte ? 0xff : value instanceof Short ? 0xffff : -1;
                    text = kind == 'x' ? Integer.toHexString(own) : Integer.toOctalString(own);
                }
                text = flags.indexOf('#') >= 0 ? (kind == 'x' ? "0x" : "0") + text : text;
                return flags.indexOf('0') >= 0 ? zeros(width - text.length()) + text : text;
            case 'f':
            case 'e':
            case 'g':
                double real = ((Number) value).doubleValue();
                if (Double.isNaN(real) || Double.isInfinite(real)) {
                    return Double.isNaN(real) ? "NaN" : real < 0 ? "-Infinity"
                            : flags.indexOf('+') >= 0 ? "+Infinity" : "Infinity";
                }
                int count = digits < 0 ? 6 : digits;
                double size = Math.abs(real);
                boolean isBig = kind == 'e';
                if (kind == 'g') {
                    count = Math.max(count, 1);
                    isBig = size != 0 && (size < 1e-4 || size >= Math.pow(10, count));
                    count -= 1 + (isBig || size == 0 ? 0 : (int) Math.floor(Math.log10(size)));
                }
                boolean isNegative = real < 0 || 1 / real < 0;
                return sign(number(size, count, isBig), isNegative, flags, width);
            default:
                throw wrong("Conversion = '" + kind + "'");
        }
    }

    private static String cut(String value, int most) {
        return most < 0 || value.length() <= most ? value : value.substring(0, most);
    }

    private static String zeros(int count) {
        return count > 0 ? "0".repeat(count) : "";
    }

    private static String sign(String number, boolean isNegative, String flags, int width) {
        String digits = number;
        if (flags.indexOf(',') >= 0) {
            int end = digits.indexOf('.') < 0 ? digits.length() : digits.indexOf('.');
            StringBuilder grouped = new StringBuilder(digits);
            for (int i = end - 3; i > 0; i -= 3) {
                grouped.insert(i, ',');
            }
            digits = grouped.toString();
        }
        boolean isWrapped = isNegative && flags.indexOf('(') >= 0;
        String front = isWrapped ? "(" : isNegative ? "-" : flags.indexOf('+') >= 0 ? "+"
                : flags.indexOf(' ') >= 0 ? " " : "";
        if (flags.indexOf('0') >= 0) {
            digits = zeros(width - front.length() - digits.length()) + digits;
        }
        return front + digits + (isWrapped ? ")" : "");
    }

    public Appendable out() {
        return text;
    }

    public void flush() {
    }

    @Override
    public void close() {
    }

    @Override
    public String toString() {
        return text.toString();
    }
}

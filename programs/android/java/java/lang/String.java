package java.lang;

import java.nio.charset.Charset;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.Formatter;
import java.util.Iterator;
import java.util.List;
import java.util.Locale;
import java.util.regex.Pattern;

/** A text. It never changes. */
public final class String implements CharSequence, Comparable<String>, java.io.Serializable {
    public static final Comparator<String> CASE_INSENSITIVE_ORDER = (one, two) -> one.compareToIgnoreCase(two);

    /** The runtime reads these too, and also makes texts itself. */
    private final char[] units;
    private int hash;

    public String() {
        units = new char[0];
    }

    public String(String other) {
        units = other.units;
    }

    public String(char[] letters) {
        units = letters.clone();
    }

    public String(char[] letters, int start, int count) {
        if (start < 0 || count < 0 || start > letters.length - count) {
            throw new StringIndexOutOfBoundsException("start " + start + ", count " + count);
        }
        units = new char[count];
        System.arraycopy(letters, start, units, 0, count);
    }

    public String(int[] points, int start, int count) {
        StringBuilder text = new StringBuilder();
        for (int i = start; i < start + count; i++) {
            text.appendCodePoint(points[i]);
        }
        units = text.toString().units;
    }

    public String(byte[] bytes) {
        units = decode(bytes, 0, bytes.length, 0);
    }

    public String(byte[] bytes, int start, int count) {
        units = decode(bytes, start, count, 0);
    }

    public String(byte[] bytes, Charset charset) {
        units = decode(bytes, 0, bytes.length, charset.kind());
    }

    public String(byte[] bytes, int start, int count, Charset charset) {
        units = decode(bytes, start, count, charset.kind());
    }

    public String(byte[] bytes, String charset) throws java.io.UnsupportedEncodingException {
        units = decode(bytes, 0, bytes.length, Charset.named(charset).kind());
    }

    public String(byte[] bytes, int start, int count, String charset)
            throws java.io.UnsupportedEncodingException {
        units = decode(bytes, start, count, Charset.named(charset).kind());
    }

    public String(StringBuilder text) {
        units = text.toString().units;
    }

    public String(StringBuffer text) {
        units = text.toString().units;
    }

    private static native char[] decode(byte[] bytes, int start, int count, int charset);

    private static native byte[] encode(String text, int charset);

    public int length() {
        return units.length;
    }

    public boolean isEmpty() {
        return units.length == 0;
    }

    public char charAt(int index) {
        if (index < 0 || index >= units.length) {
            throw new StringIndexOutOfBoundsException("length=" + units.length + "; index=" + index);
        }
        return units[index];
    }

    public int codePointAt(int index) {
        return Character.codePointAt(this, index);
    }

    public int codePointBefore(int index) {
        return Character.codePointBefore(this, index);
    }

    public int codePointCount(int start, int end) {
        return Character.codePointCount(this, start, end);
    }

    public int offsetByCodePoints(int index, int count) {
        return Character.offsetByCodePoints(this, index, count);
    }

    public void getChars(int start, int end, char[] to, int place) {
        System.arraycopy(units, start, to, place, end - start);
    }

    public byte[] getBytes() {
        return encode(this, 0);
    }

    public byte[] getBytes(Charset charset) {
        return encode(this, charset.kind());
    }

    public byte[] getBytes(String charset) throws java.io.UnsupportedEncodingException {
        return encode(this, Charset.named(charset).kind());
    }

    @Override
    public boolean equals(Object other) {
        return this == other || (other instanceof String && isSame(this, (String) other, false));
    }

    private static native boolean isSame(String one, String two, boolean ignoresCase);

    public boolean contentEquals(CharSequence other) {
        return other.length() == length() && equals(other.toString());
    }

    public boolean contentEquals(StringBuffer other) {
        return equals(other.toString());
    }

    public boolean equalsIgnoreCase(String other) {
        return other != null && other.units.length == units.length && isSame(this, other, true);
    }

    @Override
    public int hashCode() {
        if (hash == 0) {
            hash = makeHash(this);
        }
        return hash;
    }

    private static native int makeHash(String text);

    @Override
    public native int compareTo(String other);

    public int compareToIgnoreCase(String other) {
        return toUpperCase().toLowerCase().compareTo(other.toUpperCase().toLowerCase());
    }

    public boolean startsWith(String start) {
        return startsWith(start, 0);
    }

    public boolean startsWith(String start, int place) {
        return regionMatches(false, place, start, 0, start.units.length);
    }

    public boolean endsWith(String end) {
        return startsWith(end, units.length - end.units.length);
    }

    public boolean regionMatches(int place, String other, int otherPlace, int count) {
        return regionMatches(false, place, other, otherPlace, count);
    }

    public boolean regionMatches(boolean ignoresCase, int place, String other, int otherPlace, int count) {
        if (place < 0 || otherPlace < 0 || place > (long) units.length - count
                || otherPlace > (long) other.units.length - count) {
            return false;
        }
        for (int i = 0; i < count; i++) {
            char one = units[place + i];
            char two = other.units[otherPlace + i];
            if (one != two && !(ignoresCase && Character.toLowerCase(Character.toUpperCase(one))
                    == Character.toLowerCase(Character.toUpperCase(two)))) {
                return false;
            }
        }
        return true;
    }

    public int indexOf(int letter) {
        return indexOf(letter, 0);
    }

    public int indexOf(int letter, int start) {
        if (letter > 0xFFFF) {
            return indexOf(new String(Character.toChars(letter)), start);
        }
        for (int i = Math.max(start, 0); i < units.length; i++) {
            if (units[i] == letter) {
                return i;
            }
        }
        return -1;
    }

    public int indexOf(String text) {
        return find(this, text, 0);
    }

    public int indexOf(String text, int start) {
        return find(this, text, Math.max(start, 0));
    }

    private static native int find(String text, String part, int start);

    public int lastIndexOf(int letter) {
        return lastIndexOf(letter, units.length - 1);
    }

    public int lastIndexOf(int letter, int start) {
        for (int i = Math.min(start, units.length - 1); i >= 0; i--) {
            if (units[i] == letter) {
                return i;
            }
        }
        return -1;
    }

    public int lastIndexOf(String text) {
        return lastIndexOf(text, units.length);
    }

    public int lastIndexOf(String text, int start) {
        for (int i = Math.min(start, units.length - text.units.length); i >= 0; i--) {
            if (startsWith(text, i)) {
                return i;
            }
        }
        return -1;
    }

    public boolean contains(CharSequence text) {
        return indexOf(text.toString()) >= 0;
    }

    public String substring(int start) {
        return substring(start, units.length);
    }

    public String substring(int start, int end) {
        if (start < 0 || end > units.length || start > end) {
            throw new StringIndexOutOfBoundsException(
                    "length=" + units.length + "; start=" + start + "; end=" + end);
        }
        return start == 0 && end == units.length ? this : new String(units, start, end - start);
    }

    @Override
    public CharSequence subSequence(int start, int end) {
        return substring(start, end);
    }

    public String concat(String other) {
        return this + other;
    }

    public String replace(char from, char to) {
        char[] letters = units.clone();
        for (int i = 0; i < letters.length; i++) {
            if (letters[i] == from) {
                letters[i] = to;
            }
        }
        return new String(letters);
    }

    public String replace(CharSequence from, CharSequence to) {
        String part = from.toString();
        int place = indexOf(part);
        if (place < 0) {
            return this;
        }
        String other = to.toString();
        StringBuilder text = new StringBuilder();
        int start = 0;
        while (place >= 0) {
            text.append(this, start, place).append(other);
            start = place + part.length();
            if (part.isEmpty()) {
                if (place >= length()) {
                    return text.toString();
                }
                text.append(charAt(place));
                start = place + 1;
                place = start;
            } else {
                place = indexOf(part, start);
            }
        }
        return text.append(this, start, length()).toString();
    }

    public boolean matches(String pattern) {
        return Pattern.matches(pattern, this);
    }

    public String replaceAll(String pattern, String to) {
        return Pattern.compile(pattern).matcher(this).replaceAll(to);
    }

    public String replaceFirst(String pattern, String to) {
        return Pattern.compile(pattern).matcher(this).replaceFirst(to);
    }

    public String[] split(String pattern) {
        return split(pattern, 0);
    }

    public String[] split(String pattern, int most) {
        boolean isPlain = pattern.length() == 1 && ".$|()[{^?*+\\".indexOf(pattern) < 0;
        boolean isQuoted = pattern.length() == 2 && pattern.charAt(0) == '\\'
                && !Character.isLetterOrDigit(pattern.charAt(1));
        if (!isPlain && !isQuoted) {
            return Pattern.compile(pattern).split(this, most);
        }
        String part = isPlain ? pattern : pattern.substring(1);
        List<String> parts = new ArrayList<>();
        int start = 0;
        for (int end = indexOf(part); end >= 0 && (most <= 0 || parts.size() < most - 1); end = indexOf(part, start)) {
            parts.add(substring(start, end));
            start = end + part.length();
        }
        parts.add(substring(start));
        while (most == 0 && parts.size() > 1 && parts.get(parts.size() - 1).isEmpty()) {
            parts.remove(parts.size() - 1);
        }
        return parts.toArray(new String[0]);
    }

    public static String join(CharSequence between, CharSequence... parts) {
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < parts.length; i++) {
            text.append(i > 0 ? between : "").append(parts[i]);
        }
        return text.toString();
    }

    public static String join(CharSequence between, Iterable<? extends CharSequence> parts) {
        StringBuilder text = new StringBuilder();
        for (Iterator<? extends CharSequence> all = parts.iterator(); all.hasNext();) {
            text.append(all.next()).append(all.hasNext() ? between : "");
        }
        return text.toString();
    }

    private static native String changeCase(String text, boolean isUpper);

    public String toLowerCase() {
        return changeCase(this, false);
    }

    public String toLowerCase(Locale locale) {
        return changeCase(this, false);
    }

    public String toUpperCase() {
        return changeCase(this, true);
    }

    public String toUpperCase(Locale locale) {
        return changeCase(this, true);
    }

    public String trim() {
        int start = 0;
        int end = units.length;
        while (start < end && units[start] <= ' ') {
            start++;
        }
        while (start < end && units[end - 1] <= ' ') {
            end--;
        }
        return substring(start, end);
    }

    public String strip() {
        return stripLeading().stripTrailing();
    }

    public String stripLeading() {
        int start = 0;
        while (start < units.length && Character.isWhitespace(units[start])) {
            start++;
        }
        return substring(start);
    }

    public String stripTrailing() {
        int end = units.length;
        while (end > 0 && Character.isWhitespace(units[end - 1])) {
            end--;
        }
        return substring(0, end);
    }

    public boolean isBlank() {
        return stripLeading().isEmpty();
    }

    public String repeat(int count) {
        if (count < 0) {
            throw new IllegalArgumentException("count is negative: " + count);
        }
        StringBuilder text = new StringBuilder(units.length * count);
        for (int i = 0; i < count; i++) {
            text.append(this);
        }
        return text.toString();
    }

    public char[] toCharArray() {
        return units.clone();
    }

    @Override
    public String toString() {
        return this;
    }

    public native String intern();

    public static String format(String pattern, Object... values) {
        return new Formatter().format(pattern, values).toString();
    }

    public static String format(Locale locale, String pattern, Object... values) {
        return new Formatter(locale).format(pattern, values).toString();
    }

    public static String valueOf(Object value) {
        return value == null ? "null" : value.toString();
    }

    public static String valueOf(char[] letters) {
        return new String(letters);
    }

    public static String valueOf(char[] letters, int start, int count) {
        return new String(letters, start, count);
    }

    public static String copyValueOf(char[] letters) {
        return new String(letters);
    }

    public static String valueOf(boolean value) {
        return value ? "true" : "false";
    }

    public static String valueOf(char value) {
        return new String(new char[] {value});
    }

    public static String valueOf(int value) {
        return Integer.toString(value);
    }

    public static String valueOf(long value) {
        return Long.toString(value);
    }

    public static String valueOf(float value) {
        return Float.toString(value);
    }

    public static String valueOf(double value) {
        return Double.toString(value);
    }
}

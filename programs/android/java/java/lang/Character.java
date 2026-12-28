package java.lang;

public final class Character implements Comparable<Character>, java.io.Serializable {
    public static final char MIN_VALUE = 0;
    public static final char MAX_VALUE = 0xffff;
    public static final int MIN_RADIX = 2;
    public static final int MAX_RADIX = 36;
    public static final int SIZE = 16;
    public static final int BYTES = 2;
    public static final int MIN_CODE_POINT = 0;
    public static final int MAX_CODE_POINT = 0x10ffff;
    public static final int MIN_SUPPLEMENTARY_CODE_POINT = 0x10000;
    public static final char MIN_HIGH_SURROGATE = 0xd800;
    public static final char MAX_HIGH_SURROGATE = 0xdbff;
    public static final char MIN_LOW_SURROGATE = 0xdc00;
    public static final char MAX_LOW_SURROGATE = 0xdfff;
    public static final char MIN_SURROGATE = 0xd800;
    public static final char MAX_SURROGATE = 0xdfff;
    public static final Class<Character> TYPE = (Class<Character>) Class.primitive('C');

    private final char value;

    public Character(char value) {
        this.value = value;
    }

    public static Character valueOf(char value) {
        return new Character(value);
    }

    public char charValue() {
        return value;
    }

    /** What is asked: 0 letter, 1 digit, 2 space, 3 upper case, 4 lower case. */
    private static native boolean is(int point, int what);

    private static native int change(int point, boolean isUpper);

    public static boolean isLetter(char letter) {
        return is(letter, 0);
    }

    public static boolean isLetter(int point) {
        return is(point, 0);
    }

    public static boolean isAlphabetic(int point) {
        return is(point, 0);
    }

    public static boolean isDigit(char letter) {
        return is(letter, 1);
    }

    public static boolean isDigit(int point) {
        return is(point, 1);
    }

    public static boolean isLetterOrDigit(char letter) {
        return is(letter, 0) || is(letter, 1);
    }

    public static boolean isLetterOrDigit(int point) {
        return is(point, 0) || is(point, 1);
    }

    public static boolean isWhitespace(char letter) {
        return isWhitespace((int) letter);
    }

    public static boolean isWhitespace(int point) {
        return point == ' ' || (point >= 9 && point <= 13) || (point >= 28 && point <= 31)
                || (point > 127 && point != 0xa0 && point != 0x2007 && point != 0x202f && is(point, 2));
    }

    public static boolean isSpaceChar(char letter) {
        return letter == ' ' || (letter > 127 && is(letter, 2));
    }

    public static boolean isUpperCase(char letter) {
        return is(letter, 3);
    }

    public static boolean isUpperCase(int point) {
        return is(point, 3);
    }

    public static boolean isLowerCase(char letter) {
        return is(letter, 4);
    }

    public static boolean isLowerCase(int point) {
        return is(point, 4);
    }

    public static boolean isISOControl(char letter) {
        return letter < 32 || (letter >= 127 && letter < 160);
    }

    public static boolean isJavaIdentifierStart(char letter) {
        return isLetter(letter) || letter == '_' || letter == '$';
    }

    public static boolean isJavaIdentifierPart(char letter) {
        return isLetterOrDigit(letter) || letter == '_' || letter == '$';
    }

    public static char toUpperCase(char letter) {
        return (char) change(letter, true);
    }

    public static int toUpperCase(int point) {
        return change(point, true);
    }

    public static char toLowerCase(char letter) {
        return (char) change(letter, false);
    }

    public static int toLowerCase(int point) {
        return change(point, false);
    }

    public static char toTitleCase(char letter) {
        return toUpperCase(letter);
    }

    public static int digit(char letter, int base) {
        return digit((int) letter, base);
    }

    public static int digit(int point, int base) {
        int value = point >= '0' && point <= '9' ? point - '0'
                : point >= 'a' && point <= 'z' ? point - 'a' + 10
                : point >= 'A' && point <= 'Z' ? point - 'A' + 10 : -1;
        return value < base ? value : -1;
    }

    public static int getNumericValue(char letter) {
        return digit(letter, 36);
    }

    public static char forDigit(int digit, int base) {
        return digit < 0 || digit >= base ? 0 : (char) (digit < 10 ? '0' + digit : 'a' + digit - 10);
    }

    public static boolean isHighSurrogate(char unit) {
        return unit >= MIN_HIGH_SURROGATE && unit <= MAX_HIGH_SURROGATE;
    }

    public static boolean isLowSurrogate(char unit) {
        return unit >= MIN_LOW_SURROGATE && unit <= MAX_LOW_SURROGATE;
    }

    public static boolean isSurrogate(char unit) {
        return unit >= MIN_SURROGATE && unit <= MAX_SURROGATE;
    }

    public static boolean isSurrogatePair(char high, char low) {
        return isHighSurrogate(high) && isLowSurrogate(low);
    }

    public static boolean isValidCodePoint(int point) {
        return point >= 0 && point <= MAX_CODE_POINT;
    }

    public static boolean isSupplementaryCodePoint(int point) {
        return point > 0xffff && point <= MAX_CODE_POINT;
    }

    public static boolean isBmpCodePoint(int point) {
        return point >>> 16 == 0;
    }

    public static int charCount(int point) {
        return point > 0xffff ? 2 : 1;
    }

    public static int toCodePoint(char high, char low) {
        return (high - MIN_HIGH_SURROGATE << 10) + (low - MIN_LOW_SURROGATE) + 0x10000;
    }

    public static char highSurrogate(int point) {
        return (char) ((point - 0x10000 >> 10) + MIN_HIGH_SURROGATE);
    }

    public static char lowSurrogate(int point) {
        return (char) ((point & 0x3ff) + MIN_LOW_SURROGATE);
    }

    public static char[] toChars(int point) {
        return point > 0xffff ? new char[] {highSurrogate(point), lowSurrogate(point)} : new char[] {(char) point};
    }

    public static int codePointAt(CharSequence text, int index) {
        char high = text.charAt(index);
        if (isHighSurrogate(high) && index + 1 < text.length() && isLowSurrogate(text.charAt(index + 1))) {
            return toCodePoint(high, text.charAt(index + 1));
        }
        return high;
    }

    public static int codePointAt(char[] text, int index) {
        return codePointAt(new String(text), index);
    }

    public static int codePointBefore(CharSequence text, int index) {
        char low = text.charAt(index - 1);
        if (isLowSurrogate(low) && index > 1 && isHighSurrogate(text.charAt(index - 2))) {
            return toCodePoint(text.charAt(index - 2), low);
        }
        return low;
    }

    public static int codePointCount(CharSequence text, int start, int end) {
        int count = 0;
        for (int i = start; i < end; i += charCount(codePointAt(text, i))) {
            count++;
        }
        return count;
    }

    public static int offsetByCodePoints(CharSequence text, int index, int count) {
        int place = index;
        for (int i = 0; i < count; i++) {
            place += charCount(codePointAt(text, place));
        }
        for (int i = 0; i > count; i--) {
            place -= charCount(codePointBefore(text, place));
        }
        return place;
    }

    public static int compare(char one, char two) {
        return one - two;
    }

    public static int hashCode(char value) {
        return value;
    }

    public static String toString(char value) {
        return String.valueOf(value);
    }

    @Override
    public int hashCode() {
        return value;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Character && ((Character) other).value == value;
    }

    @Override
    public int compareTo(Character other) {
        return value - other.value;
    }

    @Override
    public String toString() {
        return String.valueOf(value);
    }
}

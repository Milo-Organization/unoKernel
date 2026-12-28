package java.lang;

public final class Long extends Number implements Comparable<Long> {
    public static final long MIN_VALUE = 0x8000000000000000L;
    public static final long MAX_VALUE = 0x7fffffffffffffffL;
    public static final int SIZE = 64;
    public static final int BYTES = 8;
    public static final Class<Long> TYPE = (Class<Long>) Class.primitive('J');

    private final long value;

    public Long(long value) {
        this.value = value;
    }

    public static Long valueOf(long value) {
        return new Long(value);
    }

    public static Long valueOf(String text) {
        return new Long(parseLong(text));
    }

    public static long parseLong(String text) {
        return parse(text, 10, MIN_VALUE, MAX_VALUE);
    }

    public static long parseLong(String text, int base) {
        return parse(text, base, MIN_VALUE, MAX_VALUE);
    }

    static long parse(String text, int base, long least, long most) {
        if (text == null) {
            throw new NumberFormatException("there is no text");
        }
        int length = text.length();
        boolean isNegative = length > 0 && text.charAt(0) == '-';
        int place = isNegative || (length > 0 && text.charAt(0) == '+') ? 1 : 0;
        // Going down from zero has room for one more than going up.
        long value = 0;
        long limit = MIN_VALUE / base;
        boolean isRight = place < length;
        for (; place < length && isRight; place++) {
            int digit = Character.digit(text.charAt(place), base);
            isRight = digit >= 0 && value >= limit && value * base >= MIN_VALUE + digit;
            value = value * base - digit;
        }
        if (isRight && !isNegative) {
            isRight = value != MIN_VALUE;
            value = -value;
        }
        if (!isRight || value < least || value > most) {
            throw new NumberFormatException("For input string: \"" + text + "\"");
        }
        return value;
    }

    public static Long decode(String text) {
        boolean isNegative = text.startsWith("-");
        String rest = isNegative || text.startsWith("+") ? text.substring(1) : text;
        int base = 10;
        if (rest.startsWith("0x") || rest.startsWith("0X")) {
            base = 16;
            rest = rest.substring(2);
        } else if (rest.startsWith("#")) {
            base = 16;
            rest = rest.substring(1);
        } else if (rest.startsWith("0") && rest.length() > 1) {
            base = 8;
            rest = rest.substring(1);
        }
        return valueOf(parseLong(isNegative ? "-" + rest : rest, base));
    }

    public static String toString(long value) {
        return toString(value, 10);
    }

    public static native String toString(long value, int base);

    private static String unsigned(long value, int bits) {
        StringBuilder text = new StringBuilder();
        long rest = value;
        do {
            text.append(Character.forDigit((int) rest & (1 << bits) - 1, 1 << bits));
            rest >>>= bits;
        } while (rest != 0);
        return text.reverse().toString();
    }

    public static String toHexString(long value) {
        return unsigned(value, 4);
    }

    public static String toOctalString(long value) {
        return unsigned(value, 3);
    }

    public static String toBinaryString(long value) {
        return unsigned(value, 1);
    }

    public static String toUnsignedString(long value) {
        if (value >= 0) {
            return toString(value);
        }
        long tenth = (value >>> 1) / 5;
        return toString(tenth) + (value - tenth * 10);
    }

    public static int compare(long one, long two) {
        return one < two ? -1 : one == two ? 0 : 1;
    }

    public static int compareUnsigned(long one, long two) {
        return compare(one + MIN_VALUE, two + MIN_VALUE);
    }

    public static long divideUnsigned(long one, long two) {
        if (two < 0) {
            return compareUnsigned(one, two) < 0 ? 0 : 1;
        }
        if (one >= 0) {
            return one / two;
        }
        long result = (one >>> 1) / two << 1;
        return compareUnsigned(one - result * two, two) >= 0 ? result + 1 : result;
    }

    public static long remainderUnsigned(long one, long two) {
        return one - divideUnsigned(one, two) * two;
    }

    public static int signum(long value) {
        return (int) (value >> 63 | -value >>> 63);
    }

    public static long sum(long one, long two) {
        return one + two;
    }

    public static long max(long one, long two) {
        return Math.max(one, two);
    }

    public static long min(long one, long two) {
        return Math.min(one, two);
    }

    public static int bitCount(long value) {
        return Integer.bitCount((int) value) + Integer.bitCount((int) (value >>> 32));
    }

    public static int numberOfLeadingZeros(long value) {
        int high = (int) (value >>> 32);
        return high != 0 ? Integer.numberOfLeadingZeros(high) : 32 + Integer.numberOfLeadingZeros((int) value);
    }

    public static int numberOfTrailingZeros(long value) {
        int low = (int) value;
        return low != 0 ? Integer.numberOfTrailingZeros(low)
                : 32 + Integer.numberOfTrailingZeros((int) (value >>> 32));
    }

    public static long highestOneBit(long value) {
        return value & MIN_VALUE >>> numberOfLeadingZeros(value);
    }

    public static long lowestOneBit(long value) {
        return value & -value;
    }

    public static long rotateLeft(long value, int distance) {
        return value << distance | value >>> -distance;
    }

    public static long rotateRight(long value, int distance) {
        return value >>> distance | value << -distance;
    }

    public static long reverse(long value) {
        return (long) Integer.reverse((int) value) << 32 | Integer.reverse((int) (value >>> 32)) & 0xffffffffL;
    }

    public static long reverseBytes(long value) {
        return (long) Integer.reverseBytes((int) value) << 32
                | Integer.reverseBytes((int) (value >>> 32)) & 0xffffffffL;
    }

    public static int hashCode(long value) {
        return (int) (value ^ value >>> 32);
    }

    @Override
    public int intValue() {
        return (int) value;
    }

    @Override
    public long longValue() {
        return value;
    }

    @Override
    public float floatValue() {
        return value;
    }

    @Override
    public double doubleValue() {
        return value;
    }

    @Override
    public int hashCode() {
        return hashCode(value);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Long && ((Long) other).value == value;
    }

    @Override
    public int compareTo(Long other) {
        return compare(value, other.value);
    }

    @Override
    public String toString() {
        return toString(value);
    }
}

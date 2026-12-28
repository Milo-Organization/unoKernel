package java.lang;

public final class Integer extends Number implements Comparable<Integer> {
    public static final int MIN_VALUE = 0x80000000;
    public static final int MAX_VALUE = 0x7fffffff;
    public static final int SIZE = 32;
    public static final int BYTES = 4;
    public static final Class<Integer> TYPE = (Class<Integer>) Class.primitive('I');
    private static final Integer[] SMALL = new Integer[256];

    private final int value;

    public Integer(int value) {
        this.value = value;
    }

    public Integer(String text) {
        value = parseInt(text);
    }

    public static Integer valueOf(int value) {
        if (value < -128 || value > 127) {
            return new Integer(value);
        }
        Integer number = SMALL[value + 128];
        if (number == null) {
            number = new Integer(value);
            SMALL[value + 128] = number;
        }
        return number;
    }

    public static Integer valueOf(String text) {
        return valueOf(parseInt(text));
    }

    public static Integer valueOf(String text, int base) {
        return valueOf(parseInt(text, base));
    }

    public static int parseInt(String text) {
        return parseInt(text, 10);
    }

    public static int parseInt(String text, int base) {
        long value = Long.parse(text, base, MIN_VALUE, MAX_VALUE);
        return (int) value;
    }

    public static int parseUnsignedInt(String text) {
        return (int) Long.parse(text, 10, 0, 0xffffffffL);
    }

    public static int parseUnsignedInt(String text, int base) {
        return (int) Long.parse(text, base, 0, 0xffffffffL);
    }

    public static Integer decode(String text) {
        return valueOf((int) (long) Long.decode(text));
    }

    public static Integer getInteger(String name) {
        return null;
    }

    public static String toString(int value) {
        return Long.toString((long) value);
    }

    public static String toString(int value, int base) {
        return Long.toString((long) value, base);
    }

    public static String toHexString(int value) {
        return Long.toString(value & 0xffffffffL, 16);
    }

    public static String toOctalString(int value) {
        return Long.toString(value & 0xffffffffL, 8);
    }

    public static String toBinaryString(int value) {
        return Long.toString(value & 0xffffffffL, 2);
    }

    public static String toUnsignedString(int value) {
        return Long.toString(value & 0xffffffffL);
    }

    public static long toUnsignedLong(int value) {
        return value & 0xffffffffL;
    }

    public static int compare(int one, int two) {
        return one < two ? -1 : one == two ? 0 : 1;
    }

    public static int compareUnsigned(int one, int two) {
        return compare(one + MIN_VALUE, two + MIN_VALUE);
    }

    public static int divideUnsigned(int one, int two) {
        return (int) ((one & 0xffffffffL) / (two & 0xffffffffL));
    }

    public static int remainderUnsigned(int one, int two) {
        return (int) ((one & 0xffffffffL) % (two & 0xffffffffL));
    }

    public static int signum(int value) {
        return value >> 31 | -value >>> 31;
    }

    public static int sum(int one, int two) {
        return one + two;
    }

    public static int max(int one, int two) {
        return Math.max(one, two);
    }

    public static int min(int one, int two) {
        return Math.min(one, two);
    }

    public static native int bitCount(int value);

    public static native int numberOfLeadingZeros(int value);

    public static native int numberOfTrailingZeros(int value);

    public static native int reverse(int value);

    public static native int reverseBytes(int value);

    public static int highestOneBit(int value) {
        return value & MIN_VALUE >>> numberOfLeadingZeros(value);
    }

    public static int lowestOneBit(int value) {
        return value & -value;
    }

    public static int rotateLeft(int value, int distance) {
        return value << distance | value >>> -distance;
    }

    public static int rotateRight(int value, int distance) {
        return value >>> distance | value << -distance;
    }

    public static int hashCode(int value) {
        return value;
    }

    @Override
    public int intValue() {
        return value;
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
        return value;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Integer && ((Integer) other).value == value;
    }

    @Override
    public int compareTo(Integer other) {
        return compare(value, other.value);
    }

    @Override
    public String toString() {
        return toString(value);
    }
}

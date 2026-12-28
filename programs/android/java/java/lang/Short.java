package java.lang;

public final class Short extends Number implements Comparable<Short> {
    public static final Class<Short> TYPE = (Class<Short>) Class.primitive('S');
    public static final short MIN_VALUE = -32768;
    public static final short MAX_VALUE = 32767;
    public static final int SIZE = 16;
    public static final int BYTES = 2;

    private static final Short[] SMALL = new Short[256];

    static {
        for (int i = 0; i < SMALL.length; i++) {
            SMALL[i] = new Short((short) (i - 128));
        }
    }

    private final short value;

    public Short(short value) {
        this.value = value;
    }

    public static Short valueOf(short value) {
        return value >= -128 && value < 128 ? SMALL[value + 128] : new Short(value);
    }

    public static Short valueOf(String text) {
        return valueOf(parseShort(text));
    }

    public static short parseShort(String text) {
        return parseShort(text, 10);
    }

    public static short parseShort(String text, int base) {
        int value = Integer.parseInt(text, base);
        if (value < MIN_VALUE || value > MAX_VALUE) {
            throw new NumberFormatException("Value out of range. Value:\"" + text + "\"");
        }
        return (short) value;
    }

    public static String toString(short value) {
        return Integer.toString(value);
    }

    public static int hashCode(short value) {
        return value;
    }

    public static int compare(short one, short two) {
        return one - two;
    }

    public static int toUnsignedInt(short value) {
        return value & 0xffff;
    }

    @Override
    public byte byteValue() {
        return (byte) value;
    }

    @Override
    public short shortValue() {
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
    public int compareTo(Short other) {
        return value - other.value;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Short && ((Short) other).value == value;
    }

    @Override
    public int hashCode() {
        return value;
    }

    @Override
    public String toString() {
        return Integer.toString(value);
    }
}

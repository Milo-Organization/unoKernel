package java.lang;

public final class Byte extends Number implements Comparable<Byte> {
    public static final Class<Byte> TYPE = (Class<Byte>) Class.primitive('B');
    public static final byte MIN_VALUE = -128;
    public static final byte MAX_VALUE = 127;
    public static final int SIZE = 8;
    public static final int BYTES = 1;

    private static final Byte[] SMALL = new Byte[256];

    static {
        for (int i = 0; i < SMALL.length; i++) {
            SMALL[i] = new Byte((byte) (i - 128));
        }
    }

    private final byte value;

    public Byte(byte value) {
        this.value = value;
    }

    public static Byte valueOf(byte value) {
        return SMALL[value + 128];
    }

    public static Byte valueOf(String text) {
        return valueOf(parseByte(text));
    }

    public static byte parseByte(String text) {
        return parseByte(text, 10);
    }

    public static byte parseByte(String text, int base) {
        int value = Integer.parseInt(text, base);
        if (value < MIN_VALUE || value > MAX_VALUE) {
            throw new NumberFormatException("Value out of range. Value:\"" + text + "\"");
        }
        return (byte) value;
    }

    public static String toString(byte value) {
        return Integer.toString(value);
    }

    public static int hashCode(byte value) {
        return value;
    }

    public static int compare(byte one, byte two) {
        return one - two;
    }

    public static int toUnsignedInt(byte value) {
        return value & 0xff;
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
    public int compareTo(Byte other) {
        return value - other.value;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Byte && ((Byte) other).value == value;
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

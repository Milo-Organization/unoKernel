package java.util;

public final class UUID implements Comparable<UUID>, java.io.Serializable {
    private final long high;
    private final long low;

    public UUID(long high, long low) {
        this.high = high;
        this.low = low;
    }

    public static UUID randomUUID() {
        java.security.SecureRandom random = new java.security.SecureRandom();
        return new UUID(random.nextLong() & ~0xf000L | 0x4000L,
                random.nextLong() & 0x3fffffffffffffffL | 0x8000000000000000L);
    }

    public static UUID fromString(String text) {
        String[] parts = text.split("-");
        if (parts.length != 5) {
            throw new IllegalArgumentException("Invalid UUID string: " + text);
        }
        long[] values = new long[5];
        for (int i = 0; i < 5; i++) {
            values[i] = Long.parseLong(parts[i], 16);
        }
        return new UUID(values[0] << 32 | (values[1] & 0xffff) << 16 | values[2] & 0xffff,
                values[3] << 48 | values[4] & 0xffffffffffffL);
    }

    public long getMostSignificantBits() {
        return high;
    }

    public long getLeastSignificantBits() {
        return low;
    }

    private static String digits(long value, int count) {
        return Long.toHexString(1L << count * 4 | value & (1L << count * 4) - 1).substring(1);
    }

    @Override
    public String toString() {
        return digits(high >> 32, 8) + "-" + digits(high >> 16, 4) + "-" + digits(high, 4) + "-"
                + digits(low >> 48, 4) + "-" + digits(low, 12);
    }

    @Override
    public int hashCode() {
        return Long.hashCode(high ^ low);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof UUID && ((UUID) other).high == high && ((UUID) other).low == low;
    }

    @Override
    public int compareTo(UUID other) {
        return high != other.high ? Long.compare(high, other.high) : Long.compare(low, other.low);
    }
}

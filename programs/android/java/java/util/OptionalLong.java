package java.util;

public final class OptionalLong {
    private final boolean isThere;
    private final long value;

    private OptionalLong(boolean isThere, long value) {
        this.isThere = isThere;
        this.value = value;
    }

    public static OptionalLong empty() {
        return new OptionalLong(false, 0);
    }

    public static OptionalLong of(long value) {
        return new OptionalLong(true, value);
    }

    public boolean isPresent() {
        return isThere;
    }

    public long getAsLong() {
        if (!isThere) {
            throw new NoSuchElementException("No value present");
        }
        return value;
    }

    public long orElse(long other) {
        return isThere ? value : other;
    }
}

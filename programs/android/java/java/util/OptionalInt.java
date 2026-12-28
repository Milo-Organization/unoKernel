package java.util;

public final class OptionalInt {
    private final boolean isThere;
    private final int value;

    private OptionalInt(boolean isThere, int value) {
        this.isThere = isThere;
        this.value = value;
    }

    public static OptionalInt empty() {
        return new OptionalInt(false, 0);
    }

    public static OptionalInt of(int value) {
        return new OptionalInt(true, value);
    }

    public boolean isPresent() {
        return isThere;
    }

    public int getAsInt() {
        if (!isThere) {
            throw new NoSuchElementException("No value present");
        }
        return value;
    }

    public int orElse(int other) {
        return isThere ? value : other;
    }
}

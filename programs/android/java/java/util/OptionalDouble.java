package java.util;

public final class OptionalDouble {
    private final boolean isThere;
    private final double value;

    private OptionalDouble(boolean isThere, double value) {
        this.isThere = isThere;
        this.value = value;
    }

    public static OptionalDouble empty() {
        return new OptionalDouble(false, 0);
    }

    public static OptionalDouble of(double value) {
        return new OptionalDouble(true, value);
    }

    public boolean isPresent() {
        return isThere;
    }

    public double getAsDouble() {
        if (!isThere) {
            throw new NoSuchElementException("No value present");
        }
        return value;
    }

    public double orElse(double other) {
        return isThere ? value : other;
    }
}

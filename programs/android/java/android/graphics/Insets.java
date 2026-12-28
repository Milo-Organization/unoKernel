package android.graphics;

public final class Insets {
    public static final Insets NONE = new Insets(0, 0, 0, 0);
    public final int left;
    public final int top;
    public final int right;
    public final int bottom;

    private Insets(int left, int top, int right, int bottom) {
        this.left = left;
        this.top = top;
        this.right = right;
        this.bottom = bottom;
    }

    public static Insets of(int left, int top, int right, int bottom) {
        return new Insets(left, top, right, bottom);
    }

    public static Insets of(Rect rect) {
        return of(rect.left, rect.top, rect.right, rect.bottom);
    }

    public static Insets max(Insets one, Insets two) {
        return of(Math.max(one.left, two.left), Math.max(one.top, two.top), Math.max(one.right, two.right),
                Math.max(one.bottom, two.bottom));
    }

    @Override
    public boolean equals(Object other) {
        if (!(other instanceof Insets)) {
            return false;
        }
        Insets insets = (Insets) other;
        return insets.left == left && insets.top == top && insets.right == right && insets.bottom == bottom;
    }

    @Override
    public int hashCode() {
        return ((left * 31 + top) * 31 + right) * 31 + bottom;
    }
}

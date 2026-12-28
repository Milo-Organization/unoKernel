package android.graphics;

public class PointF {
    public float x;
    public float y;

    public PointF() {
    }

    public PointF(float x, float y) {
        set(x, y);
    }

    public PointF(Point other) {
        set(other.x, other.y);
    }

    public PointF(PointF other) {
        set(other.x, other.y);
    }

    public final void set(float x, float y) {
        this.x = x;
        this.y = y;
    }

    public final void set(PointF other) {
        set(other.x, other.y);
    }

    public final void offset(float x, float y) {
        set(this.x + x, this.y + y);
    }

    public final void negate() {
        set(-x, -y);
    }

    public final float length() {
        return length(x, y);
    }

    public static float length(float x, float y) {
        return (float) Math.hypot(x, y);
    }

    public final boolean equals(float x, float y) {
        return this.x == x && this.y == y;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof PointF && equals(((PointF) other).x, ((PointF) other).y);
    }

    @Override
    public int hashCode() {
        return 31 * Float.floatToIntBits(x) + Float.floatToIntBits(y);
    }

    @Override
    public String toString() {
        return "PointF(" + x + ", " + y + ")";
    }
}

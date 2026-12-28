package android.graphics;

public class RectF {
    public float left;
    public float top;
    public float right;
    public float bottom;

    public RectF() {
    }

    public RectF(float left, float top, float right, float bottom) {
        set(left, top, right, bottom);
    }

    public RectF(RectF other) {
        if (other != null) {
            set(other);
        }
    }

    public RectF(Rect other) {
        if (other != null) {
            set(other);
        }
    }

    public void set(float left, float top, float right, float bottom) {
        this.left = left;
        this.top = top;
        this.right = right;
        this.bottom = bottom;
    }

    public void set(RectF other) {
        set(other.left, other.top, other.right, other.bottom);
    }

    public void set(Rect other) {
        set(other.left, other.top, other.right, other.bottom);
    }

    public void setEmpty() {
        set(0, 0, 0, 0);
    }

    public final boolean isEmpty() {
        return left >= right || top >= bottom;
    }

    public final float width() {
        return right - left;
    }

    public final float height() {
        return bottom - top;
    }

    public final float centerX() {
        return (left + right) * 0.5f;
    }

    public final float centerY() {
        return (top + bottom) * 0.5f;
    }

    public void offset(float x, float y) {
        set(left + x, top + y, right + x, bottom + y);
    }

    public void offsetTo(float x, float y) {
        set(x, y, right + x - left, bottom + y - top);
    }

    public void inset(float x, float y) {
        set(left + x, top + y, right - x, bottom - y);
    }

    public boolean contains(float x, float y) {
        return !isEmpty() && x >= left && x < right && y >= top && y < bottom;
    }

    public boolean contains(float left, float top, float right, float bottom) {
        return !isEmpty() && this.left <= left && this.top <= top && this.right >= right && this.bottom >= bottom;
    }

    public boolean contains(RectF other) {
        return contains(other.left, other.top, other.right, other.bottom);
    }

    public boolean intersects(float left, float top, float right, float bottom) {
        return this.left < right && left < this.right && this.top < bottom && top < this.bottom;
    }

    public static boolean intersects(RectF one, RectF two) {
        return one.intersects(two.left, two.top, two.right, two.bottom);
    }

    public boolean intersect(float left, float top, float right, float bottom) {
        if (!intersects(left, top, right, bottom)) {
            return false;
        }
        set(Math.max(this.left, left), Math.max(this.top, top), Math.min(this.right, right),
                Math.min(this.bottom, bottom));
        return true;
    }

    public boolean intersect(RectF other) {
        return intersect(other.left, other.top, other.right, other.bottom);
    }

    public boolean setIntersect(RectF one, RectF two) {
        if (!intersects(one, two)) {
            return false;
        }
        set(one);
        return intersect(two);
    }

    public void union(float left, float top, float right, float bottom) {
        if (left >= right || top >= bottom) {
            return;
        }
        if (isEmpty()) {
            set(left, top, right, bottom);
        } else {
            set(Math.min(this.left, left), Math.min(this.top, top), Math.max(this.right, right),
                    Math.max(this.bottom, bottom));
        }
    }

    public void union(RectF other) {
        union(other.left, other.top, other.right, other.bottom);
    }

    public void union(float x, float y) {
        set(Math.min(left, x), Math.min(top, y), Math.max(right, x), Math.max(bottom, y));
    }

    public void sort() {
        set(Math.min(left, right), Math.min(top, bottom), Math.max(left, right), Math.max(top, bottom));
    }

    public void round(Rect result) {
        result.set(Math.round(left), Math.round(top), Math.round(right), Math.round(bottom));
    }

    public void roundOut(Rect result) {
        result.set((int) Math.floor(left), (int) Math.floor(top), (int) Math.ceil(right), (int) Math.ceil(bottom));
    }

    @Override
    public boolean equals(Object other) {
        if (!(other instanceof RectF)) {
            return false;
        }
        RectF rect = (RectF) other;
        return rect.left == left && rect.top == top && rect.right == right && rect.bottom == bottom;
    }

    @Override
    public int hashCode() {
        return ((int) left * 31 + (int) top) * 31 + (int) right * 31 + (int) bottom;
    }

    @Override
    public String toString() {
        return "RectF(" + left + ", " + top + ", " + right + ", " + bottom + ")";
    }
}

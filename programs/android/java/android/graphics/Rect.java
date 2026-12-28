package android.graphics;

public final class Rect implements android.os.Parcelable {
    public int left;
    public int top;
    public int right;
    public int bottom;

    public Rect() {
    }

    public Rect(int left, int top, int right, int bottom) {
        set(left, top, right, bottom);
    }

    public Rect(Rect other) {
        if (other != null) {
            set(other);
        }
    }

    public void set(int left, int top, int right, int bottom) {
        this.left = left;
        this.top = top;
        this.right = right;
        this.bottom = bottom;
    }

    public void set(Rect other) {
        set(other.left, other.top, other.right, other.bottom);
    }

    public void setEmpty() {
        set(0, 0, 0, 0);
    }

    public boolean isEmpty() {
        return left >= right || top >= bottom;
    }

    public int width() {
        return right - left;
    }

    public int height() {
        return bottom - top;
    }

    public int centerX() {
        return left + right >> 1;
    }

    public int centerY() {
        return top + bottom >> 1;
    }

    public float exactCenterX() {
        return (left + right) * 0.5f;
    }

    public float exactCenterY() {
        return (top + bottom) * 0.5f;
    }

    public void offset(int x, int y) {
        set(left + x, top + y, right + x, bottom + y);
    }

    public void offsetTo(int x, int y) {
        set(x, y, right + x - left, bottom + y - top);
    }

    public void inset(int x, int y) {
        inset(x, y, x, y);
    }

    public void inset(int left, int top, int right, int bottom) {
        set(this.left + left, this.top + top, this.right - right, this.bottom - bottom);
    }

    public boolean contains(int x, int y) {
        return !isEmpty() && x >= left && x < right && y >= top && y < bottom;
    }

    public boolean contains(int left, int top, int right, int bottom) {
        return !isEmpty() && this.left <= left && this.top <= top && this.right >= right && this.bottom >= bottom;
    }

    public boolean contains(Rect other) {
        return contains(other.left, other.top, other.right, other.bottom);
    }

    public boolean intersects(int left, int top, int right, int bottom) {
        return this.left < right && left < this.right && this.top < bottom && top < this.bottom;
    }

    public static boolean intersects(Rect one, Rect two) {
        return one.intersects(two.left, two.top, two.right, two.bottom);
    }

    public boolean intersect(int left, int top, int right, int bottom) {
        if (!intersects(left, top, right, bottom)) {
            return false;
        }
        set(Math.max(this.left, left), Math.max(this.top, top), Math.min(this.right, right),
                Math.min(this.bottom, bottom));
        return true;
    }

    public boolean intersect(Rect other) {
        return intersect(other.left, other.top, other.right, other.bottom);
    }

    public boolean setIntersect(Rect one, Rect two) {
        if (!intersects(one, two)) {
            return false;
        }
        set(one);
        return intersect(two);
    }

    public void union(int left, int top, int right, int bottom) {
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

    public void union(Rect other) {
        union(other.left, other.top, other.right, other.bottom);
    }

    public void union(int x, int y) {
        set(Math.min(left, x), Math.min(top, y), Math.max(right, x), Math.max(bottom, y));
    }

    public void sort() {
        set(Math.min(left, right), Math.min(top, bottom), Math.max(left, right), Math.max(top, bottom));
    }

    @Override
    public boolean equals(Object other) {
        if (!(other instanceof Rect)) {
            return false;
        }
        Rect rect = (Rect) other;
        return rect.left == left && rect.top == top && rect.right == right && rect.bottom == bottom;
    }

    @Override
    public int hashCode() {
        return ((left * 31 + top) * 31 + right) * 31 + bottom;
    }

    @Override
    public String toString() {
        return "Rect(" + left + ", " + top + " - " + right + ", " + bottom + ")";
    }

    public String toShortString() {
        return "[" + left + "," + top + "][" + right + "," + bottom + "]";
    }

    public String flattenToString() {
        return left + " " + top + " " + right + " " + bottom;
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(android.os.Parcel parcel, int flags) {
        parcel.writeInt(left);
        parcel.writeInt(top);
        parcel.writeInt(right);
        parcel.writeInt(bottom);
    }
}

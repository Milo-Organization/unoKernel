package android.graphics;

/** Only the area around everything, which is enough for most uses. */
public class Region {
    public enum Op {
        DIFFERENCE, INTERSECT, UNION, XOR, REVERSE_DIFFERENCE, REPLACE
    }

    private final Rect bounds = new Rect();
    private Path path;

    public Region() {
    }

    public Region(Region other) {
        set(other);
    }

    public Region(Rect rect) {
        bounds.set(rect);
    }

    public Region(int left, int top, int right, int bottom) {
        bounds.set(left, top, right, bottom);
    }

    public void setEmpty() {
        bounds.setEmpty();
        path = null;
    }

    public boolean set(Region other) {
        bounds.set(other.bounds);
        path = other.path;
        return true;
    }

    public boolean set(Rect rect) {
        return set(rect.left, rect.top, rect.right, rect.bottom);
    }

    public boolean set(int left, int top, int right, int bottom) {
        bounds.set(left, top, right, bottom);
        path = null;
        return true;
    }

    public boolean setPath(Path path, Region clip) {
        RectF area = new RectF();
        path.computeBounds(area, true);
        area.roundOut(bounds);
        if (!bounds.intersect(clip.bounds)) {
            bounds.setEmpty();
        }
        this.path = new Path(path);
        return !bounds.isEmpty();
    }

    public boolean isEmpty() {
        return bounds.isEmpty();
    }

    public boolean isRect() {
        return !isEmpty() && path == null;
    }

    public Rect getBounds() {
        return new Rect(bounds);
    }

    public boolean getBounds(Rect result) {
        result.set(bounds);
        return !isEmpty();
    }

    public boolean contains(int x, int y) {
        if (!bounds.contains(x, y)) {
            return false;
        }
        if (path == null) {
            return true;
        }
        float[] same = {1, 0, 0, 0, 1, 0};
        byte[] cover = uno.Raster.cover(path.kinds, path.kindCount, path.points, same, path.hasHoles(), x, y, x + 1,
                y + 1, null);
        return (cover[0] & 0xFF) > 127;
    }

    public void translate(int x, int y) {
        bounds.offset(x, y);
        if (path != null) {
            path.offset(x, y);
        }
    }

    public boolean op(Rect rect, Op op) {
        if (op == Op.INTERSECT) {
            if (!bounds.intersect(rect)) {
                bounds.setEmpty();
            }
        } else if (op == Op.UNION) {
            bounds.union(rect);
        } else if (op == Op.REPLACE) {
            bounds.set(rect);
        }
        return !isEmpty();
    }

    public boolean op(int left, int top, int right, int bottom, Op op) {
        return op(new Rect(left, top, right, bottom), op);
    }

    public boolean op(Region other, Op op) {
        return op(other.bounds, op);
    }

    public final boolean union(Rect rect) {
        return op(rect, Op.UNION);
    }
}

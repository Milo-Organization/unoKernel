package android.graphics;

public final class Outline {
    /** Nothing, a rectangle or a path. */
    private boolean hasRect;
    private Path path;
    private final Rect rect = new Rect();
    private float radius;
    private float alpha;

    public Outline() {
    }

    public Outline(Outline other) {
        set(other);
    }

    public void set(Outline other) {
        hasRect = other.hasRect;
        path = other.path == null ? null : new Path(other.path);
        rect.set(other.rect);
        radius = other.radius;
        alpha = other.alpha;
    }

    public void setEmpty() {
        hasRect = false;
        path = null;
        radius = 0;
    }

    public boolean isEmpty() {
        return !hasRect && path == null;
    }

    public boolean canClip() {
        return !isEmpty();
    }

    public float getAlpha() {
        return alpha;
    }

    public void setAlpha(float alpha) {
        this.alpha = alpha;
    }

    public void setRect(int left, int top, int right, int bottom) {
        setRoundRect(left, top, right, bottom, 0);
    }

    public void setRect(Rect rect) {
        setRoundRect(rect, 0);
    }

    public void setRoundRect(int left, int top, int right, int bottom, float radius) {
        setEmpty();
        hasRect = left < right && top < bottom;
        rect.set(left, top, right, bottom);
        this.radius = radius;
    }

    public void setRoundRect(Rect rect, float radius) {
        setRoundRect(rect.left, rect.top, rect.right, rect.bottom, radius);
    }

    public void setOval(int left, int top, int right, int bottom) {
        if (right - left == bottom - top) {
            setRoundRect(left, top, right, bottom, (right - left) / 2f);
            return;
        }
        Path oval = new Path();
        oval.addOval(left, top, right, bottom, Path.Direction.CW);
        setPath(oval);
    }

    public void setOval(Rect rect) {
        setOval(rect.left, rect.top, rect.right, rect.bottom);
    }

    public void setPath(Path path) {
        setEmpty();
        this.path = path.isEmpty() ? null : new Path(path);
        RectF bounds = new RectF();
        path.computeBounds(bounds, true);
        bounds.roundOut(rect);
    }

    public void setConvexPath(Path path) {
        setPath(path);
    }

    public void offset(int x, int y) {
        rect.offset(x, y);
        if (path != null) {
            path.offset(x, y);
        }
    }

    public boolean getRect(Rect result) {
        result.set(rect);
        return hasRect;
    }

    public float getRadius() {
        return radius;
    }

    /** The shape as a path, for canvases that only draw inside of it. */
    public Path toPath() {
        if (path != null) {
            return path;
        }
        Path result = new Path();
        result.addRoundRect(rect.left, rect.top, rect.right, rect.bottom, radius, radius, Path.Direction.CW);
        return result;
    }
}

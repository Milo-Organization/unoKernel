package android.graphics;

import java.util.Arrays;

public class Path {
    static final byte MOVE = 0;
    static final byte LINE = 1;
    static final byte QUAD = 2;
    static final byte CUBIC = 3;
    static final byte CLOSE = 4;
    /** How far the control points of a quarter of a circle are away, in radii. */
    private static final float ROUND = 0.5522848f;

    public enum FillType {
        WINDING, EVEN_ODD, INVERSE_WINDING, INVERSE_EVEN_ODD
    }

    public enum Direction {
        CW, CCW
    }

    public enum Op {
        DIFFERENCE, INTERSECT, UNION, XOR, REVERSE_DIFFERENCE
    }

    byte[] kinds = new byte[8];
    float[] points = new float[32];
    int kindCount;
    int pointCount;
    private FillType fill = FillType.WINDING;
    private float startX;
    private float startY;

    public Path() {
    }

    public Path(Path other) {
        if (other != null) {
            set(other);
        }
    }

    public void set(Path other) {
        kinds = other.kinds.clone();
        points = other.points.clone();
        kindCount = other.kindCount;
        pointCount = other.pointCount;
        fill = other.fill;
        startX = other.startX;
        startY = other.startY;
    }

    public void reset() {
        rewind();
        fill = FillType.WINDING;
    }

    public void rewind() {
        kindCount = 0;
        pointCount = 0;
        startX = 0;
        startY = 0;
    }

    public boolean isEmpty() {
        return kindCount == 0;
    }

    public FillType getFillType() {
        return fill;
    }

    public void setFillType(FillType fill) {
        this.fill = fill;
    }

    public boolean isInverseFillType() {
        return fill.ordinal() >= 2;
    }

    final boolean hasHoles() {
        return fill == FillType.EVEN_ODD || fill == FillType.INVERSE_EVEN_ODD;
    }

    public void incReserve(int more) {
    }

    private void add(byte kind, int count) {
        if (kindCount == kinds.length) {
            kinds = Arrays.copyOf(kinds, kindCount * 2);
        }
        kinds[kindCount++] = kind;
        if (pointCount + count > points.length) {
            points = Arrays.copyOf(points, points.length * 2);
        }
    }

    private void point(float x, float y) {
        points[pointCount++] = x;
        points[pointCount++] = y;
    }

    private float lastX() {
        return isClosed() ? startX : points[pointCount - 2];
    }

    private float lastY() {
        return isClosed() ? startY : points[pointCount - 1];
    }

    private boolean isClosed() {
        return kindCount == 0 || kinds[kindCount - 1] == CLOSE;
    }

    private void start() {
        if (isClosed()) {
            moveTo(startX, startY);
        }
    }

    public void moveTo(float x, float y) {
        if (kindCount > 0 && kinds[kindCount - 1] == MOVE) {
            pointCount -= 2;
        } else {
            add(MOVE, 2);
        }
        point(x, y);
        startX = x;
        startY = y;
    }

    public void rMoveTo(float x, float y) {
        moveTo(lastX() + x, lastY() + y);
    }

    public void lineTo(float x, float y) {
        start();
        add(LINE, 2);
        point(x, y);
    }

    public void rLineTo(float x, float y) {
        lineTo(lastX() + x, lastY() + y);
    }

    public void quadTo(float a, float b, float x, float y) {
        start();
        add(QUAD, 4);
        point(a, b);
        point(x, y);
    }

    public void rQuadTo(float a, float b, float x, float y) {
        float lastX = lastX();
        float lastY = lastY();
        quadTo(lastX + a, lastY + b, lastX + x, lastY + y);
    }

    public void cubicTo(float a, float b, float c, float d, float x, float y) {
        start();
        add(CUBIC, 6);
        point(a, b);
        point(c, d);
        point(x, y);
    }

    public void rCubicTo(float a, float b, float c, float d, float x, float y) {
        float lastX = lastX();
        float lastY = lastY();
        cubicTo(lastX + a, lastY + b, lastX + c, lastY + d, lastX + x, lastY + y);
    }

    public void close() {
        if (!isClosed()) {
            add(CLOSE, 0);
        }
    }

    public void arcTo(RectF oval, float start, float sweep) {
        arcTo(oval, start, sweep, false);
    }

    public void arcTo(RectF oval, float start, float sweep, boolean isNew) {
        arcTo(oval.left, oval.top, oval.right, oval.bottom, start, sweep, isNew);
    }

    public void arcTo(float left, float top, float right, float bottom, float start, float sweep, boolean isNew) {
        float x = (left + right) / 2;
        float y = (top + bottom) / 2;
        float width = (right - left) / 2;
        float height = (bottom - top) / 2;
        sweep = Math.max(-360, Math.min(360, sweep));
        double angle = Math.toRadians(start);
        float sin = (float) Math.sin(angle);
        float cos = (float) Math.cos(angle);
        if (isNew || kindCount == 0) {
            moveTo(x + width * cos, y + height * sin);
        } else if (lastX() != x + width * cos || lastY() != y + height * sin) {
            lineTo(x + width * cos, y + height * sin);
        }
        int count = (int) Math.ceil(Math.abs(sweep) / 90 - 0.001f);
        if (count == 0) {
            return;
        }
        double step = Math.toRadians(sweep) / count;
        float reach = (float) (4.0 / 3 * Math.tan(step / 4));
        for (int i = 0; i < count; i++) {
            angle += step;
            float nextSin = (float) Math.sin(angle);
            float nextCos = (float) Math.cos(angle);
            cubicTo(x + width * (cos - reach * sin), y + height * (sin + reach * cos),
                    x + width * (nextCos + reach * nextSin), y + height * (nextSin - reach * nextCos),
                    x + width * nextCos, y + height * nextSin);
            sin = nextSin;
            cos = nextCos;
        }
    }

    public void addArc(RectF oval, float start, float sweep) {
        arcTo(oval, start, sweep, true);
    }

    public void addArc(float left, float top, float right, float bottom, float start, float sweep) {
        arcTo(left, top, right, bottom, start, sweep, true);
    }

    public void addRect(RectF rect, Direction direction) {
        addRect(rect.left, rect.top, rect.right, rect.bottom, direction);
    }

    public void addRect(float left, float top, float right, float bottom, Direction direction) {
        boolean isBack = direction == Direction.CCW;
        moveTo(left, top);
        lineTo(isBack ? left : right, isBack ? bottom : top);
        lineTo(right, bottom);
        lineTo(isBack ? right : left, isBack ? top : bottom);
        close();
    }

    public void addOval(RectF oval, Direction direction) {
        addOval(oval.left, oval.top, oval.right, oval.bottom, direction);
    }

    public void addOval(float left, float top, float right, float bottom, Direction direction) {
        arcTo(left, top, right, bottom, 0, direction == Direction.CCW ? -360 : 360, true);
        close();
    }

    public void addCircle(float x, float y, float radius, Direction direction) {
        addOval(x - radius, y - radius, x + radius, y + radius, direction);
    }

    public void addRoundRect(RectF rect, float radiusX, float radiusY, Direction direction) {
        addRoundRect(rect.left, rect.top, rect.right, rect.bottom, radiusX, radiusY, direction);
    }

    public void addRoundRect(float left, float top, float right, float bottom, float radiusX, float radiusY,
            Direction direction) {
        float[] radii = {radiusX, radiusY, radiusX, radiusY, radiusX, radiusY, radiusX, radiusY};
        addRoundRect(left, top, right, bottom, radii, direction);
    }

    public void addRoundRect(RectF rect, float[] radii, Direction direction) {
        addRoundRect(rect.left, rect.top, rect.right, rect.bottom, radii, direction);
    }

    public void addRoundRect(float left, float top, float right, float bottom, float[] radii, Direction direction) {
        float width = right - left;
        float height = bottom - top;
        float fit = 1;
        fit = Math.min(fit, share(width, radii[0] + radii[2]));
        fit = Math.min(fit, share(height, radii[3] + radii[5]));
        fit = Math.min(fit, share(width, radii[4] + radii[6]));
        fit = Math.min(fit, share(height, radii[7] + radii[1]));
        float[] r = new float[8];
        for (int i = 0; i < 8; i++) {
            r[i] = Math.max(0, radii[i] * fit);
        }
        float k = 1 - ROUND;
        int first = pointCount;
        moveTo(left + r[0], top);
        lineTo(right - r[2], top);
        cubicTo(right - r[2] * k, top, right, top + r[3] * k, right, top + r[3]);
        lineTo(right, bottom - r[5]);
        cubicTo(right, bottom - r[5] * k, right - r[4] * k, bottom, right - r[4], bottom);
        lineTo(left + r[6], bottom);
        cubicTo(left + r[6] * k, bottom, left, bottom - r[7] * k, left, bottom - r[7]);
        lineTo(left, top + r[1]);
        cubicTo(left, top + r[1] * k, left + r[0] * k, top, left + r[0], top);
        close();
        if (direction == Direction.CCW) {
            // The same points from the other side. Lines and curves take turns, so they still fit after the first.
            int last = pointCount - 2;
            for (int a = first, b = last; a < b; a += 2, b -= 2) {
                float x = points[a];
                float y = points[a + 1];
                points[a] = points[b];
                points[a + 1] = points[b + 1];
                points[b] = x;
                points[b + 1] = y;
            }
            byte[] order = {MOVE, CUBIC, LINE, CUBIC, LINE, CUBIC, LINE, CUBIC, LINE, CLOSE};
            System.arraycopy(order, 0, kinds, kindCount - order.length, order.length);
        }
    }

    private static float share(float room, float needed) {
        return needed > room && needed > 0 ? room / needed : 1;
    }

    static int length(byte kind) {
        return kind == CLOSE ? 0 : kind == CUBIC ? 6 : kind == QUAD ? 4 : 2;
    }

    public void addPath(Path other) {
        addPath(other, 0, 0);
    }

    public void addPath(Path other, float x, float y) {
        Matrix matrix = new Matrix();
        matrix.setTranslate(x, y);
        addPath(other, matrix);
    }

    public void addPath(Path other, Matrix matrix) {
        float[] moved = new float[other.pointCount];
        matrix.mapPoints(moved, 0, other.points, 0, other.pointCount / 2);
        kinds = Arrays.copyOf(kinds, Math.max(kinds.length, kindCount + other.kindCount + 8));
        points = Arrays.copyOf(points, Math.max(points.length, pointCount + other.pointCount + 16));
        System.arraycopy(other.kinds, 0, kinds, kindCount, other.kindCount);
        System.arraycopy(moved, 0, points, pointCount, moved.length);
        kindCount += other.kindCount;
        pointCount += moved.length;
    }

    public void offset(float x, float y) {
        for (int i = 0; i < pointCount; i += 2) {
            points[i] += x;
            points[i + 1] += y;
        }
        startX += x;
        startY += y;
    }

    public void offset(float x, float y, Path result) {
        result.set(this);
        result.offset(x, y);
    }

    public void transform(Matrix matrix) {
        matrix.mapPoints(points, 0, points, 0, pointCount / 2);
        float[] start = {startX, startY};
        matrix.mapPoints(start);
        startX = start[0];
        startY = start[1];
    }

    public void transform(Matrix matrix, Path result) {
        if (result != null && result != this) {
            result.set(this);
            result.transform(matrix);
        } else {
            transform(matrix);
        }
    }

    public void setLastPoint(float x, float y) {
        if (pointCount > 1) {
            points[pointCount - 2] = x;
            points[pointCount - 1] = y;
        }
    }

    public void computeBounds(RectF bounds, boolean isExact) {
        if (pointCount == 0) {
            bounds.setEmpty();
            return;
        }
        bounds.set(points[0], points[1], points[0], points[1]);
        for (int i = 2; i < pointCount; i += 2) {
            bounds.union(points[i], points[i + 1]);
        }
    }

    public boolean isRect(RectF rect) {
        if (kindCount < 4 || kindCount > 6 || pointCount < 8) {
            return false;
        }
        for (int i = 1; i < kindCount; i++) {
            if (kinds[i] != LINE && kinds[i] != CLOSE) {
                return false;
            }
        }
        for (int i = 0; i + 3 < pointCount; i += 2) {
            if (points[i] != points[i + 2] && points[i + 1] != points[i + 3]) {
                return false;
            }
        }
        if (rect != null) {
            computeBounds(rect, true);
        }
        return true;
    }

    public boolean isConvex() {
        return false;
    }

    /** Only works well for shapes that do not cut each other, or for both together. */
    public boolean op(Path other, Op op) {
        return op(this, other, op);
    }

    public boolean op(Path one, Path two, Op op) {
        Path result = new Path(one);
        if (op == Op.UNION) {
            result.addPath(two);
        } else if (op == Op.DIFFERENCE || op == Op.XOR) {
            result.addPath(two);
            result.fill = FillType.EVEN_ODD;
        } else if (op == Op.REVERSE_DIFFERENCE) {
            result = new Path(two);
            result.addPath(one);
            result.fill = FillType.EVEN_ODD;
        }
        set(result);
        return true;
    }
}

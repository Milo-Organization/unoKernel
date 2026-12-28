package android.graphics;

import uno.Raster;

public class Canvas {
    public static final int ALL_SAVE_FLAG = 0x1F;
    public static final int MATRIX_SAVE_FLAG = 1;
    public static final int CLIP_SAVE_FLAG = 2;
    private static final int[] ONLY_BLACK = {0, Color.BLACK};

    /** What `restore` brings back. */
    private static final class Saved {
        final float[] matrix = new float[6];
        int left;
        int top;
        int right;
        int bottom;
        byte[] limit;
        int limitLeft;
        int limitTop;
        int limitWidth;
        /** The picture before, if this one is a layer that goes on top of it. */
        Bitmap below;
        int originX;
        int originY;
        Paint paint;
        Saved previous;
    }

    private Bitmap bitmap;
    private int[] pixels;
    private float[] matrix = {1, 0, 0, 0, 1, 0};
    private final int[] state = new int[Raster.STATE_SIZE];
    private byte[] limit;
    private Saved saved;
    private int saveCount = 1;
    private DrawFilter drawFilter;
    /** Where the pixels of a layer are in the picture. */
    private int originX;
    private int originY;
    private final RectF area = new RectF();

    public Canvas() {
        state[Raster.MODE] = 3;
    }

    public Canvas(Bitmap bitmap) {
        this();
        setBitmap(bitmap);
    }

    public void setBitmap(Bitmap bitmap) {
        saved = null;
        saveCount = 1;
        matrix = new float[] {1, 0, 0, 0, 1, 0};
        limit = null;
        originX = 0;
        originY = 0;
        use(bitmap);
        if (bitmap != null) {
            clipTo(0, 0, bitmap.width, bitmap.height);
        }
    }

    private void use(Bitmap bitmap) {
        this.bitmap = bitmap;
        if (bitmap != null) {
            pixels = bitmap.pixels;
            state[Raster.WIDTH] = bitmap.width;
        }
    }

    private void clipTo(int left, int top, int right, int bottom) {
        state[Raster.LEFT] = left;
        state[Raster.TOP] = top;
        state[Raster.RIGHT] = Math.max(left, right);
        state[Raster.BOTTOM] = Math.max(top, bottom);
    }

    public int getWidth() {
        return bitmap == null ? 0 : bitmap.width;
    }

    public int getHeight() {
        return bitmap == null ? 0 : bitmap.height;
    }

    public int getDensity() {
        return 160;
    }

    public void setDensity(int density) {
    }

    public boolean isOpaque() {
        return bitmap != null && !bitmap.hasAlpha();
    }

    public boolean isHardwareAccelerated() {
        return false;
    }

    public int getMaximumBitmapWidth() {
        return 8192;
    }

    public int getMaximumBitmapHeight() {
        return 8192;
    }

    public DrawFilter getDrawFilter() {
        return drawFilter;
    }

    public void setDrawFilter(DrawFilter filter) {
        drawFilter = filter;
    }

    // Saving and restoring.

    private Saved push() {
        Saved now = new Saved();
        System.arraycopy(matrix, 0, now.matrix, 0, 6);
        now.left = state[Raster.LEFT];
        now.top = state[Raster.TOP];
        now.right = state[Raster.RIGHT];
        now.bottom = state[Raster.BOTTOM];
        now.limit = limit;
        now.limitLeft = state[Raster.LIMIT_LEFT];
        now.limitTop = state[Raster.LIMIT_TOP];
        now.limitWidth = state[Raster.LIMIT_WIDTH];
        now.originX = originX;
        now.originY = originY;
        now.previous = saved;
        saved = now;
        saveCount++;
        return now;
    }

    public int save() {
        push();
        return saveCount - 1;
    }

    public int save(int flags) {
        return save();
    }

    public int saveLayer(RectF bounds, Paint paint) {
        if (bounds == null) {
            return saveLayer(-1e6f, -1e6f, 1e6f, 1e6f, paint);
        }
        return saveLayer(bounds.left, bounds.top, bounds.right, bounds.bottom, paint);
    }

    public int saveLayer(RectF bounds, Paint paint, int flags) {
        return saveLayer(bounds, paint);
    }

    public int saveLayer(float left, float top, float right, float bottom, Paint paint) {
        Saved now = push();
        clipRect(left, top, right, bottom);
        int x = state[Raster.LEFT];
        int y = state[Raster.TOP];
        int width = Math.max(1, state[Raster.RIGHT] - x);
        int height = Math.max(1, state[Raster.BOTTOM] - y);
        now.below = bitmap;
        now.paint = paint == null ? null : new Paint(paint);
        use(new Bitmap(width, height, new int[width * height], true));
        // The layer has its own pixels, and everything goes to the same place as before.
        matrix[2] -= x;
        matrix[5] -= y;
        clipTo(0, 0, state[Raster.RIGHT] - x, state[Raster.BOTTOM] - y);
        limit = null;
        originX = x;
        originY = y;
        return saveCount - 1;
    }

    public int saveLayerAlpha(RectF bounds, int alpha) {
        Paint paint = new Paint();
        paint.setAlpha(alpha);
        return saveLayer(bounds, paint);
    }

    public int saveLayerAlpha(RectF bounds, int alpha, int flags) {
        return saveLayerAlpha(bounds, alpha);
    }

    public int saveLayerAlpha(float left, float top, float right, float bottom, int alpha) {
        return saveLayerAlpha(new RectF(left, top, right, bottom), alpha);
    }

    public void restore() {
        if (saved == null) {
            throw new IllegalStateException("Underflow in restore - more restores than saves");
        }
        Saved now = saved;
        Bitmap layer = bitmap;
        int x = originX;
        int y = originY;
        saved = now.previous;
        saveCount--;
        System.arraycopy(now.matrix, 0, matrix, 0, 6);
        clipTo(now.left, now.top, now.right, now.bottom);
        limit = now.limit;
        state[Raster.LIMIT_LEFT] = now.limitLeft;
        state[Raster.LIMIT_TOP] = now.limitTop;
        state[Raster.LIMIT_WIDTH] = now.limitWidth;
        originX = now.originX;
        originY = now.originY;
        if (now.below != null) {
            use(now.below);
            float[] here = {1, 0, 0, 0, 1, 0};
            int[] source = picture(layer, here, x, y, 1, 1, now.paint == null ? 255 : now.paint.getAlpha(), false);
            state[Raster.MODE] = now.paint == null ? 3 : now.paint.mode();
            state[Raster.SOFT] = 0;
            state[Raster.FLAGS] = bitmap.isScreen ? Raster.SOLID : 0;
            Raster.box(pixels, state, limit, x, y, x + layer.width, y + layer.height, source, layer.pixels,
                    now.paint == null ? null : now.paint.filter());
        }
    }

    public int getSaveCount() {
        return saveCount;
    }

    public void restoreToCount(int count) {
        if (count < 1) {
            throw new IllegalArgumentException("Underflow in restoreToCount - more restores than saves");
        }
        while (saveCount > count) {
            restore();
        }
    }

    // Moving and turning.

    public void translate(float x, float y) {
        matrix[2] += matrix[0] * x + matrix[1] * y;
        matrix[5] += matrix[3] * x + matrix[4] * y;
    }

    public void scale(float x, float y) {
        matrix[0] *= x;
        matrix[3] *= x;
        matrix[1] *= y;
        matrix[4] *= y;
    }

    public final void scale(float x, float y, float centerX, float centerY) {
        translate(centerX, centerY);
        scale(x, y);
        translate(-centerX, -centerY);
    }

    public void rotate(float degrees) {
        Matrix turned = new Matrix();
        turned.setRotate(degrees);
        concat(turned);
    }

    public final void rotate(float degrees, float centerX, float centerY) {
        Matrix turned = new Matrix();
        turned.setRotate(degrees, centerX, centerY);
        concat(turned);
    }

    public void skew(float x, float y) {
        Matrix leaned = new Matrix();
        leaned.setSkew(x, y);
        concat(leaned);
    }

    public void concat(Matrix other) {
        if (other != null) {
            Matrix.multiply(matrix, matrix, other.values);
        }
    }

    public void setMatrix(Matrix other) {
        System.arraycopy(other == null ? new float[] {1, 0, 0, 0, 1, 0} : other.values, 0, matrix, 0, 6);
        matrix[2] -= originX;
        matrix[5] -= originY;
    }

    public void getMatrix(Matrix result) {
        System.arraycopy(matrix, 0, result.values, 0, 6);
        result.values[2] += originX;
        result.values[5] += originY;
    }

    public final Matrix getMatrix() {
        Matrix result = new Matrix();
        getMatrix(result);
        return result;
    }

    // Clipping.

    public boolean clipRect(float left, float top, float right, float bottom) {
        if (matrix[1] == 0 && matrix[3] == 0 || matrix[0] == 0 && matrix[4] == 0) {
            Matrix.map(matrix, area, left, top, right, bottom);
            clipTo(Math.max(state[Raster.LEFT], Math.round(area.left)),
                    Math.max(state[Raster.TOP], Math.round(area.top)),
                    Math.min(state[Raster.RIGHT], Math.round(area.right)),
                    Math.min(state[Raster.BOTTOM], Math.round(area.bottom)));
            return !isClipEmpty();
        }
        Path path = new Path();
        path.addRect(left, top, right, bottom, Path.Direction.CW);
        return clipPath(path);
    }

    public boolean clipRect(int left, int top, int right, int bottom) {
        return clipRect((float) left, (float) top, (float) right, (float) bottom);
    }

    public boolean clipRect(Rect rect) {
        return clipRect((float) rect.left, (float) rect.top, (float) rect.right, (float) rect.bottom);
    }

    public boolean clipRect(RectF rect) {
        return clipRect(rect.left, rect.top, rect.right, rect.bottom);
    }

    public boolean clipRect(Rect rect, Region.Op op) {
        return op == Region.Op.DIFFERENCE ? clipOutRect(rect) : clipRect(rect);
    }

    public boolean clipRect(RectF rect, Region.Op op) {
        return op == Region.Op.DIFFERENCE ? clipOutRect(rect) : clipRect(rect);
    }

    public boolean clipRect(float left, float top, float right, float bottom, Region.Op op) {
        return clipRect(new RectF(left, top, right, bottom), op);
    }

    public boolean clipOutRect(RectF rect) {
        return clipOutRect(rect.left, rect.top, rect.right, rect.bottom);
    }

    public boolean clipOutRect(Rect rect) {
        return clipOutRect((float) rect.left, (float) rect.top, (float) rect.right, (float) rect.bottom);
    }

    public boolean clipOutRect(int left, int top, int right, int bottom) {
        return clipOutRect((float) left, (float) top, (float) right, (float) bottom);
    }

    public boolean clipOutRect(float left, float top, float right, float bottom) {
        Path path = new Path();
        path.addRect(left, top, right, bottom, Path.Direction.CW);
        return clipOutPath(path);
    }

    public boolean clipPath(Path path) {
        if (path.isInverseFillType()) {
            return clipOutPath(path);
        }
        if (path.isRect(area) && matrix[1] == 0 && matrix[3] == 0) {
            return clipRect(area.left, area.top, area.right, area.bottom);
        }
        path.computeBounds(area, true);
        Matrix.map(matrix, area, area.left, area.top, area.right, area.bottom);
        clipTo(Math.max(state[Raster.LEFT], (int) Math.floor(area.left)),
                Math.max(state[Raster.TOP], (int) Math.floor(area.top)),
                Math.min(state[Raster.RIGHT], (int) Math.ceil(area.right)),
                Math.min(state[Raster.BOTTOM], (int) Math.ceil(area.bottom)));
        if (!isClipEmpty()) {
            limitTo(path, path.hasHoles());
        }
        return !isClipEmpty();
    }

    public boolean clipPath(Path path, Region.Op op) {
        return op == Region.Op.DIFFERENCE ? clipOutPath(path) : clipPath(path);
    }

    public boolean clipOutPath(Path path) {
        if (isClipEmpty()) {
            return false;
        }
        // Everything around the path is what is left of the whole.
        Path rest = new Path(path);
        RectF whole = new RectF(state[Raster.LEFT], state[Raster.TOP], state[Raster.RIGHT], state[Raster.BOTTOM]);
        float[] back = new float[6];
        if (Matrix.invert(matrix, back)) {
            Matrix.map(back, whole, whole.left - 2, whole.top - 2, whole.right + 2, whole.bottom + 2);
        }
        rest.addRect(whole, Path.Direction.CW);
        limitTo(rest, true);
        return true;
    }

    /** Only draws where a path is from now on. */
    private void limitTo(Path path, boolean hasHoles) {
        int left = state[Raster.LEFT];
        int top = state[Raster.TOP];
        int right = state[Raster.RIGHT];
        int bottom = state[Raster.BOTTOM];
        int width = right - left;
        byte[] old = null;
        if (limit != null) {
            old = new byte[width * (bottom - top)];
            int oldWidth = state[Raster.LIMIT_WIDTH];
            int start = (top - state[Raster.LIMIT_TOP]) * oldWidth + left - state[Raster.LIMIT_LEFT];
            for (int y = 0; y < bottom - top; y++) {
                System.arraycopy(limit, start + y * oldWidth, old, y * width, width);
            }
        }
        limit = Raster.cover(path.kinds, path.kindCount, path.points, matrix, hasHoles, left, top, right, bottom, old);
        state[Raster.LIMIT_LEFT] = left;
        state[Raster.LIMIT_TOP] = top;
        state[Raster.LIMIT_WIDTH] = width;
    }

    private boolean isClipEmpty() {
        return state[Raster.LEFT] >= state[Raster.RIGHT] || state[Raster.TOP] >= state[Raster.BOTTOM];
    }

    public boolean getClipBounds(Rect result) {
        if (isClipEmpty()) {
            result.setEmpty();
            return false;
        }
        float[] back = new float[6];
        RectF whole = new RectF();
        if (Matrix.invert(matrix, back)) {
            Matrix.map(back, whole, state[Raster.LEFT], state[Raster.TOP], state[Raster.RIGHT], state[Raster.BOTTOM]);
        }
        whole.roundOut(result);
        return true;
    }

    public final Rect getClipBounds() {
        Rect result = new Rect();
        getClipBounds(result);
        return result;
    }

    public boolean quickReject(float left, float top, float right, float bottom) {
        Matrix.map(matrix, area, left, top, right, bottom);
        return area.right <= state[Raster.LEFT] || area.left >= state[Raster.RIGHT]
                || area.bottom <= state[Raster.TOP] || area.top >= state[Raster.BOTTOM];
    }

    public boolean quickReject(RectF rect) {
        return quickReject(rect.left, rect.top, rect.right, rect.bottom);
    }

    public boolean quickReject(float left, float top, float right, float bottom, EdgeType type) {
        return quickReject(left, top, right, bottom);
    }

    public boolean quickReject(RectF rect, EdgeType type) {
        return quickReject(rect);
    }

    public enum EdgeType {
        BW, AA
    }

    public enum VertexMode {
        TRIANGLES, TRIANGLE_STRIP, TRIANGLE_FAN
    }

    // Shapes.

    /** Tells the drawing code how to mix. False if nothing would change. */
    private boolean prepare(Paint paint, boolean hasHoles) {
        if (pixels == null || isClipEmpty()) {
            return false;
        }
        state[Raster.MODE] = paint == null ? 3 : paint.mode();
        state[Raster.SOFT] = paint == null ? 0 : paint.soft();
        state[Raster.FLAGS] = (bitmap.isScreen ? Raster.SOLID : 0) | (hasHoles ? Raster.HOLES : 0);
        bitmap.change();
        return true;
    }

    /** Draws something in the color of its shadow, further down. */
    private float[] prepareShadow(Paint paint) {
        state[Raster.SOFT] = Math.round(paint.shadowRadius);
        float[] moved = matrix.clone();
        moved[2] += paint.shadowX;
        moved[5] += paint.shadowY;
        return moved;
    }

    private static int[] shadowSource(Paint paint) {
        int alpha = Color.alpha(paint.shadowColor);
        alpha = alpha == 255 ? paint.getAlpha() : alpha * paint.getAlpha() / 255;
        return new int[] {0, paint.shadowColor & 0xFFFFFF | alpha << 24};
    }

    public void drawPath(Path path, Paint paint) {
        if (!prepare(paint, path.hasHoles()) || path.isEmpty()) {
            return;
        }
        float[] lines = paint.lines();
        if (paint.shadowRadius > 0) {
            Raster.fill(pixels, state, limit, path.kinds, path.kindCount, path.points, prepareShadow(paint), lines,
                    shadowSource(paint), null, null);
            state[Raster.SOFT] = paint.soft();
        }
        int[] source = paint.source(matrix);
        if (paint.getStyle() == Paint.Style.FILL_AND_STROKE) {
            Raster.fill(pixels, state, limit, path.kinds, path.kindCount, path.points, matrix, null, source,
                    paint.pixels(), paint.filter());
        }
        Raster.fill(pixels, state, limit, path.kinds, path.kindCount, path.points, matrix, lines, source,
                paint.pixels(), paint.filter());
    }

    public void drawRect(float left, float top, float right, float bottom, Paint paint) {
        if (paint.getStyle() == Paint.Style.FILL && matrix[1] == 0 && matrix[3] == 0 && paint.shadowRadius == 0
                && paint.soft() == 0) {
            Matrix.map(matrix, area, left, top, right, bottom);
            int x = Math.round(area.left);
            int y = Math.round(area.top);
            int toX = Math.round(area.right);
            int toY = Math.round(area.bottom);
            if (!paint.isAntiAlias() || x == area.left && y == area.top && toX == area.right && toY == area.bottom) {
                if (prepare(paint, false)) {
                    Raster.box(pixels, state, limit, x, y, toX, toY, paint.source(matrix), paint.pixels(),
                            paint.filter());
                }
                return;
            }
        }
        Path path = new Path();
        path.addRect(Math.min(left, right), Math.min(top, bottom), Math.max(left, right), Math.max(top, bottom),
                Path.Direction.CW);
        drawPath(path, paint);
    }

    public void drawRect(RectF rect, Paint paint) {
        drawRect(rect.left, rect.top, rect.right, rect.bottom, paint);
    }

    public void drawRect(Rect rect, Paint paint) {
        drawRect(rect.left, rect.top, rect.right, rect.bottom, paint);
    }

    public void drawRoundRect(float left, float top, float right, float bottom, float radiusX, float radiusY,
            Paint paint) {
        Path path = new Path();
        path.addRoundRect(left, top, right, bottom, radiusX, radiusY, Path.Direction.CW);
        drawPath(path, paint);
    }

    public void drawRoundRect(RectF rect, float radiusX, float radiusY, Paint paint) {
        drawRoundRect(rect.left, rect.top, rect.right, rect.bottom, radiusX, radiusY, paint);
    }

    public void drawDoubleRoundRect(RectF outer, float outerX, float outerY, RectF inner, float innerX, float innerY,
            Paint paint) {
        Path path = new Path();
        path.addRoundRect(outer, outerX, outerY, Path.Direction.CW);
        path.addRoundRect(inner, innerX, innerY, Path.Direction.CW);
        path.setFillType(Path.FillType.EVEN_ODD);
        drawPath(path, paint);
    }

    public void drawOval(float left, float top, float right, float bottom, Paint paint) {
        Path path = new Path();
        path.addOval(left, top, right, bottom, Path.Direction.CW);
        drawPath(path, paint);
    }

    public void drawOval(RectF oval, Paint paint) {
        drawOval(oval.left, oval.top, oval.right, oval.bottom, paint);
    }

    public void drawCircle(float x, float y, float radius, Paint paint) {
        if (radius > 0) {
            drawOval(x - radius, y - radius, x + radius, y + radius, paint);
        }
    }

    public void drawArc(RectF oval, float start, float sweep, boolean useCenter, Paint paint) {
        Path path = new Path();
        boolean isWhole = Math.abs(sweep) >= 360;
        if (useCenter && !isWhole) {
            path.moveTo(oval.centerX(), oval.centerY());
        }
        path.arcTo(oval, start, sweep, !useCenter || isWhole);
        if (useCenter || isWhole) {
            path.close();
        }
        drawPath(path, paint);
    }

    public void drawArc(float left, float top, float right, float bottom, float start, float sweep, boolean useCenter,
            Paint paint) {
        drawArc(new RectF(left, top, right, bottom), start, sweep, useCenter, paint);
    }

    /** Some things always are lines, no matter what the paint says. */
    private static Paint lined(Paint paint) {
        if (paint.getStyle() == Paint.Style.STROKE) {
            return paint;
        }
        Paint lined = new Paint(paint);
        lined.setStyle(Paint.Style.STROKE);
        return lined;
    }

    public void drawLine(float x, float y, float toX, float toY, Paint paint) {
        Path path = new Path();
        path.moveTo(x, y);
        path.lineTo(toX, toY);
        drawPath(path, lined(paint));
    }

    public void drawLines(float[] points, int start, int count, Paint paint) {
        Path path = new Path();
        for (int i = start; i + 3 < start + count; i += 4) {
            path.moveTo(points[i], points[i + 1]);
            path.lineTo(points[i + 2], points[i + 3]);
        }
        drawPath(path, lined(paint));
    }

    public void drawLines(float[] points, Paint paint) {
        drawLines(points, 0, points.length, paint);
    }

    public void drawPoint(float x, float y, Paint paint) {
        drawPoints(new float[] {x, y}, 0, 2, paint);
    }

    public void drawPoints(float[] points, int start, int count, Paint paint) {
        float half = Math.max(1, paint.getStrokeWidth()) / 2;
        Paint filled = new Paint(paint);
        filled.setStyle(Paint.Style.FILL);
        for (int i = start; i + 1 < start + count; i += 2) {
            float x = points[i];
            float y = points[i + 1];
            if (paint.getStrokeCap() == Paint.Cap.ROUND) {
                drawCircle(x, y, half, filled);
            } else {
                drawRect(x - half, y - half, x + half, y + half, filled);
            }
        }
    }

    public void drawPoints(float[] points, Paint paint) {
        drawPoints(points, 0, points.length, paint);
    }

    public void drawPaint(Paint paint) {
        if (prepare(paint, false)) {
            Raster.box(pixels, state, limit, state[Raster.LEFT], state[Raster.TOP], state[Raster.RIGHT],
                    state[Raster.BOTTOM], paint.source(matrix), paint.pixels(), paint.filter());
        }
    }

    public void drawColor(int color) {
        drawColor(color, PorterDuff.Mode.SRC_OVER);
    }

    public void drawColor(long color) {
        drawColor((int) (color >>> 32));
    }

    public void drawColor(int color, PorterDuff.Mode mode) {
        drawMode(color, mode.number);
    }

    public void drawColor(int color, BlendMode mode) {
        drawMode(color, mode.number);
    }

    private void drawMode(int color, int mode) {
        if (prepare(null, false)) {
            state[Raster.MODE] = mode;
            Raster.box(pixels, state, limit, state[Raster.LEFT], state[Raster.TOP], state[Raster.RIGHT],
                    state[Raster.BOTTOM], new int[] {0, color}, null, null);
        }
    }

    public void drawARGB(int alpha, int red, int green, int blue) {
        drawColor(Color.argb(alpha, red, green, blue));
    }

    public void drawRGB(int red, int green, int blue) {
        drawColor(Color.rgb(red, green, blue));
    }

    /** A soft shadow for a rounded area, which only draws around it. */
    public void drawShadow(int left, int top, int right, int bottom, float radius, float blur, float offset,
            int alpha) {
        if (prepare(null, false) && matrix[1] == 0 && matrix[3] == 0) {
            Matrix.map(matrix, area, left, top, right, bottom);
            float scale = Math.abs(matrix[0]);
            Raster.shadow(pixels, state, limit, Math.round(area.left), Math.round(area.top), Math.round(area.right),
                    Math.round(area.bottom), Math.round(radius * scale), Math.round(blur * scale),
                    Math.round(offset * scale), alpha);
        }
    }

    // Pictures.

    /** Describes a picture that starts at a place and has a size there. */
    private static int[] picture(Bitmap bitmap, float[] matrix, float x, float y, float scaleX, float scaleY,
            int alpha, boolean isSmooth) {
        float[] whole = matrix.clone();
        whole[2] += whole[0] * x + whole[1] * y;
        whole[5] += whole[3] * x + whole[4] * y;
        whole[0] *= scaleX;
        whole[3] *= scaleX;
        whole[1] *= scaleY;
        whole[4] *= scaleY;
        float[] back = new float[6];
        Matrix.invert(whole, back);
        int[] numbers = {4, alpha, 0, 0, 0, 0, 0, 0, 0, 0, bitmap.width, bitmap.height, isSmooth ? 1 : 0};
        for (int i = 0; i < 6; i++) {
            numbers[4 + i] = Float.floatToRawIntBits(back[i]);
        }
        return numbers;
    }

    private void drawPart(Bitmap bitmap, float fromX, float fromY, float fromWidth, float fromHeight, float left,
            float top, float right, float bottom, Paint paint) {
        if (bitmap.isRecycled()) {
            throw new RuntimeException("Canvas: trying to use a recycled bitmap");
        }
        if (fromWidth <= 0 || fromHeight <= 0 || !prepare(paint, false)) {
            return;
        }
        float scaleX = (right - left) / fromWidth;
        float scaleY = (bottom - top) / fromHeight;
        float size = (float) Math.sqrt(Math.abs(matrix[0] * matrix[4] - matrix[1] * matrix[3]));
        Bitmap near = bitmap.near(Math.max(scaleX, scaleY) * size);
        float smallerX = bitmap.width / (float) near.width;
        float smallerY = bitmap.height / (float) near.height;
        int[] source = picture(near, matrix, left - fromX * scaleX, top - fromY * scaleY, scaleX * smallerX,
                scaleY * smallerY, paint == null ? 255 : paint.getAlpha(), paint == null || paint.isFilterBitmap()
                || near != bitmap || size * scaleX != 1);
        int[] filter = paint == null ? null : paint.filter();
        if (bitmap.getConfig() == Bitmap.Config.ALPHA_8 && paint != null) {
            // It only says where the color goes.
            filter = new int[] {1, paint.color | 0xFF000000, PorterDuff.Mode.SRC_IN.number};
        }
        if (matrix[1] == 0 && matrix[3] == 0) {
            Matrix.map(matrix, area, left, top, right, bottom);
            Raster.box(pixels, state, limit, Math.round(area.left), Math.round(area.top), Math.round(area.right),
                    Math.round(area.bottom), source, near.pixels, filter);
            return;
        }
        Path path = new Path();
        path.addRect(left, top, right, bottom, Path.Direction.CW);
        Raster.fill(pixels, state, limit, path.kinds, path.kindCount, path.points, matrix, null, source, near.pixels,
                filter);
    }

    public void drawBitmap(Bitmap bitmap, float left, float top, Paint paint) {
        drawPart(bitmap, 0, 0, bitmap.width, bitmap.height, left, top, left + bitmap.width, top + bitmap.height,
                paint);
    }

    public void drawBitmap(Bitmap bitmap, Rect from, RectF to, Paint paint) {
        if (from == null) {
            drawPart(bitmap, 0, 0, bitmap.width, bitmap.height, to.left, to.top, to.right, to.bottom, paint);
        } else {
            drawPart(bitmap, from.left, from.top, from.width(), from.height(), to.left, to.top, to.right, to.bottom,
                    paint);
        }
    }

    public void drawBitmap(Bitmap bitmap, Rect from, Rect to, Paint paint) {
        drawBitmap(bitmap, from, new RectF(to), paint);
    }

    public void drawBitmap(Bitmap bitmap, Matrix matrix, Paint paint) {
        save();
        concat(matrix);
        drawBitmap(bitmap, 0, 0, paint);
        restore();
    }

    public void drawBitmap(int[] colors, int start, int stride, int x, int y, int width, int height, boolean hasAlpha,
            Paint paint) {
        drawBitmap(Bitmap.createBitmap(colors, start, stride, width, height, Bitmap.Config.ARGB_8888), x, y, paint);
    }

    public void drawPicture(Picture picture) {
        picture.draw(this);
    }

    // Text.

    public void drawText(String text, int start, int end, float x, float y, Paint paint) {
        if (start >= end || !prepare(paint, false)) {
            return;
        }
        if (paint.getTextAlign() != Paint.Align.LEFT) {
            float width = paint.measureText(text, start, end);
            x -= paint.getTextAlign() == Paint.Align.CENTER ? width / 2 : width;
        }
        drawRun(text, start, end, x, y, false, paint);
    }

    /** Text that all goes in one direction. The place is its left side. */
    public void drawRun(String text, int start, int end, float x, float y, boolean isBack, Paint paint) {
        if (start >= end || !prepare(paint, false)) {
            return;
        }
        if (paint.shadowRadius > 0) {
            Raster.text(pixels, state, limit, text, start, end, x, y, paint.font(), paint.getTextSize(),
                    prepareShadow(paint), shadowSource(paint), null, null, isBack);
            state[Raster.SOFT] = paint.soft();
        }
        int[] source = paint.source(matrix);
        if (paint.getLetterSpacing() != 0 || paint.getTextScaleX() != 1) {
            float[] widths = new float[end - start];
            paint.getAdvances(text, start, end, widths, 0);
            float at = x;
            for (int i = start; i < end; i += Character.charCount(text.codePointAt(i))) {
                Raster.text(pixels, state, limit, text, i, i + Character.charCount(text.codePointAt(i)), at, y,
                        paint.font(), paint.getTextSize(), matrix, source, paint.pixels(), paint.filter(), isBack);
                at += widths[i - start];
            }
        } else {
            Raster.text(pixels, state, limit, text, start, end, x, y, paint.font(), paint.getTextSize(), matrix,
                    source, paint.pixels(), paint.filter(), isBack);
        }
        if (paint.isUnderlineText() || paint.isStrikeThruText()) {
            float width = paint.measureText(text, start, end);
            float thick = Math.max(1, Math.round(paint.getTextSize() / 16));
            Paint line = new Paint(paint);
            line.setStyle(Paint.Style.FILL);
            if (paint.isUnderlineText()) {
                float top = Math.round(y + paint.getTextSize() / 9);
                drawRect(x, top, x + width, top + thick, line);
            }
            if (paint.isStrikeThruText()) {
                float top = Math.round(y - paint.getTextSize() * 0.3f);
                drawRect(x, top, x + width, top + thick, line);
            }
        }
    }

    public void drawText(String text, float x, float y, Paint paint) {
        drawText(text, 0, text.length(), x, y, paint);
    }

    public void drawText(CharSequence text, int start, int end, float x, float y, Paint paint) {
        drawText(text.toString(), start, end, x, y, paint);
    }

    public void drawText(char[] text, int start, int count, float x, float y, Paint paint) {
        drawText(new String(text, start, count), 0, count, x, y, paint);
    }

    public void drawTextRun(CharSequence text, int start, int end, int contextStart, int contextEnd, float x, float y,
            boolean isBack, Paint paint) {
        drawRun(text.toString(), start, end, x, y, isBack, paint);
    }

    public void drawTextOnPath(String text, Path path, float across, float down, Paint paint) {
        PathMeasure measure = new PathMeasure(path, false);
        float[] widths = new float[text.length()];
        paint.getTextWidths(text, widths);
        float at = across;
        Matrix place = new Matrix();
        for (int i = 0; i < text.length(); i++) {
            if (at + widths[i] / 2 > measure.getLength()) {
                break;
            }
            measure.getMatrix(at + widths[i] / 2, place, 3);
            save();
            concat(place);
            drawRun(text, i, i + 1, -widths[i] / 2, down, false, paint);
            restore();
            at += widths[i];
        }
    }
}


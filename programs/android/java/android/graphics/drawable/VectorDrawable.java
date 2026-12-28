package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PathMeasure;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Shader;
import android.util.AttributeSet;
import android.util.TypedValue;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;
import uno.Gradient;
import uno.PathData;

/** A picture that is made of paths, so it is sharp at any size. */
public class VectorDrawable extends Drawable {
    /** Several parts that move together. Its values can be animated by their names. */
    static final class Group {
        String name;
        float rotation;
        float pivotX;
        float pivotY;
        float scaleX = 1;
        float scaleY = 1;
        float translateX;
        float translateY;
        final List<Object> parts = new ArrayList<>();

        public void setRotation(float value) {
            rotation = value;
        }

        public float getRotation() {
            return rotation;
        }

        public void setPivotX(float value) {
            pivotX = value;
        }

        public float getPivotX() {
            return pivotX;
        }

        public void setPivotY(float value) {
            pivotY = value;
        }

        public float getPivotY() {
            return pivotY;
        }

        public void setScaleX(float value) {
            scaleX = value;
        }

        public float getScaleX() {
            return scaleX;
        }

        public void setScaleY(float value) {
            scaleY = value;
        }

        public float getScaleY() {
            return scaleY;
        }

        public void setTranslateX(float value) {
            translateX = value;
        }

        public float getTranslateX() {
            return translateX;
        }

        public void setTranslateY(float value) {
            translateY = value;
        }

        public float getTranslateY() {
            return translateY;
        }

        Group copy(Map<String, Object> names) {
            Group copy = new Group();
            copy.name = name;
            copy.rotation = rotation;
            copy.pivotX = pivotX;
            copy.pivotY = pivotY;
            copy.scaleX = scaleX;
            copy.scaleY = scaleY;
            copy.translateX = translateX;
            copy.translateY = translateY;
            for (Object part : parts) {
                copy.parts.add(part instanceof Group ? ((Group) part).copy(names) : ((Shape) part).copy(names));
            }
            if (name != null) {
                names.put(name, copy);
            }
            return copy;
        }
    }

    /** One path. */
    static final class Shape implements Cloneable {
        String name;
        boolean isClip;
        PathData data;
        ColorStateList fill;
        Shader fillShader;
        int fillColor;
        ColorStateList stroke;
        Shader strokeShader;
        int strokeColor;
        float strokeWidth;
        float strokeAlpha = 1;
        float fillAlpha = 1;
        float trimPathStart;
        float trimPathEnd = 1;
        float trimPathOffset;
        int cap;
        int join;
        float miter = 4;
        boolean isEvenOdd;
        private Path path;

        Shape copy(Map<String, Object> names) {
            try {
                Shape copy = (Shape) clone();
                if (name != null) {
                    names.put(name, copy);
                }
                return copy;
            } catch (CloneNotSupportedException error) {
                throw new AssertionError(error);
            }
        }

        public void setPathData(PathData data) {
            this.data = data;
            path = null;
        }

        public PathData getPathData() {
            return data;
        }

        public void setFillColor(int color) {
            fillColor = color;
            fill = null;
            fillShader = null;
        }

        public int getFillColor() {
            return fillColor;
        }

        public void setStrokeColor(int color) {
            strokeColor = color;
            stroke = null;
            strokeShader = null;
        }

        public int getStrokeColor() {
            return strokeColor;
        }

        public void setStrokeWidth(float value) {
            strokeWidth = value;
        }

        public float getStrokeWidth() {
            return strokeWidth;
        }

        public void setStrokeAlpha(float value) {
            strokeAlpha = value;
        }

        public float getStrokeAlpha() {
            return strokeAlpha;
        }

        public void setFillAlpha(float value) {
            fillAlpha = value;
        }

        public float getFillAlpha() {
            return fillAlpha;
        }

        public void setTrimPathStart(float value) {
            trimPathStart = value;
            path = null;
        }

        public float getTrimPathStart() {
            return trimPathStart;
        }

        public void setTrimPathEnd(float value) {
            trimPathEnd = value;
            path = null;
        }

        public float getTrimPathEnd() {
            return trimPathEnd;
        }

        public void setTrimPathOffset(float value) {
            trimPathOffset = value;
            path = null;
        }

        public float getTrimPathOffset() {
            return trimPathOffset;
        }

        Path path() {
            if (path == null) {
                path = data == null ? new Path() : data.toPath();
                if (trimPathStart != 0 || trimPathEnd != 1) {
                    path = trim(path);
                }
                path.setFillType(isEvenOdd ? Path.FillType.EVEN_ODD : Path.FillType.WINDING);
            }
            return path;
        }

        private Path trim(Path whole) {
            Path result = new Path();
            PathMeasure measure = new PathMeasure(whole, false);
            float start = (trimPathStart + trimPathOffset) % 1;
            float end = (trimPathEnd + trimPathOffset) % 1;
            do {
                float length = measure.getLength();
                if (start > end || trimPathEnd - trimPathStart >= 1) {
                    measure.getSegment(start * length, length, result, true);
                    measure.getSegment(0, end * length, result, true);
                } else {
                    measure.getSegment(start * length, end * length, result, true);
                }
            } while (measure.nextContour());
            return result;
        }
    }

    private float width;
    private float height;
    private float viewWidth;
    private float viewHeight;
    private float rootAlpha = 1;
    private int alpha = 255;
    private boolean isMirrored;
    private ColorStateList tint;
    private PorterDuff.Mode tintMode;
    private ColorFilter filter;
    private Group root = new Group();
    private Map<String, Object> names = new HashMap<>();
    private boolean hasStates;

    @Override
    protected Drawable copy() {
        VectorDrawable copy = (VectorDrawable) super.copy();
        copy.names = new HashMap<>();
        copy.root = root.copy(copy.names);
        return copy;
    }

    /** The part with a name, for animations. */
    Object part(String name) {
        Object part = names.get(name);
        return part == null ? this : part;
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.width,
            android.R.attr.height, android.R.attr.viewportWidth, android.R.attr.viewportHeight,
            android.R.attr.alpha, android.R.attr.autoMirrored, android.R.attr.tint, android.R.attr.tintMode,
            android.R.attr.name});
        width = values.getDimension(0, 0);
        height = values.getDimension(1, 0);
        viewWidth = values.getFloat(2, 1);
        viewHeight = values.getFloat(3, 1);
        rootAlpha = values.getFloat(4, 1);
        isMirrored = values.getBoolean(5, false);
        tint = values.getColorStateList(6);
        tintMode = tintMode(values.getInt(7, -1));
        if (values.getString(8) != null) {
            names.put(values.getString(8), this);
        }
        values.recycle();
        readParts(root, resources, parser, attributes, theme);
    }

    private void readParts(Group group, Resources resources, XmlPullParser parser, AttributeSet attributes,
            Resources.Theme theme) throws XmlPullParserException, IOException {
        int depth = parser.getDepth();
        while (nextInside(parser, depth)) {
            String name = parser.getName();
            if (name.equals("group")) {
                Group inner = readGroup(resources, attributes, theme);
                group.parts.add(inner);
                readParts(inner, resources, parser, attributes, theme);
            } else if (name.equals("path") || name.equals("clip-path")) {
                group.parts.add(readShape(resources, attributes, theme, name.equals("clip-path")));
            }
        }
    }

    private Group readGroup(Resources resources, AttributeSet attributes, Resources.Theme theme) {
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.name,
            android.R.attr.rotation, android.R.attr.pivotX, android.R.attr.pivotY, android.R.attr.scaleX,
            android.R.attr.scaleY, android.R.attr.translateX, android.R.attr.translateY});
        Group group = new Group();
        group.name = values.getString(0);
        group.rotation = values.getFloat(1, 0);
        group.pivotX = values.getFloat(2, 0);
        group.pivotY = values.getFloat(3, 0);
        group.scaleX = values.getFloat(4, 1);
        group.scaleY = values.getFloat(5, 1);
        group.translateX = values.getFloat(6, 0);
        group.translateY = values.getFloat(7, 0);
        values.recycle();
        if (group.name != null) {
            names.put(group.name, group);
        }
        return group;
    }

    private Shape readShape(Resources resources, AttributeSet attributes, Resources.Theme theme, boolean isClip) {
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.name,
            android.R.attr.pathData, android.R.attr.fillColor, android.R.attr.strokeColor,
            android.R.attr.strokeWidth, android.R.attr.strokeAlpha, android.R.attr.fillAlpha,
            android.R.attr.trimPathStart, android.R.attr.trimPathEnd, android.R.attr.trimPathOffset,
            android.R.attr.strokeLineCap, android.R.attr.strokeLineJoin, android.R.attr.strokeMiterLimit,
            android.R.attr.fillType});
        Shape shape = new Shape();
        shape.isClip = isClip;
        shape.name = values.getString(0);
        String text = values.getString(1);
        shape.data = text == null ? null : PathData.parse(text);
        TypedValue value = new TypedValue();
        shape.fillShader = values.getValue(2, value) ? Gradient.read(resources, value, theme) : null;
        shape.fill = shape.fillShader == null ? values.getColorStateList(2) : null;
        shape.fillColor = shape.fill == null ? 0 : shape.fill.getDefaultColor();
        shape.strokeShader = values.getValue(3, value) ? Gradient.read(resources, value, theme) : null;
        shape.stroke = shape.strokeShader == null ? values.getColorStateList(3) : null;
        shape.strokeColor = shape.stroke == null ? 0 : shape.stroke.getDefaultColor();
        hasStates |= shape.fill != null && shape.fill.isStateful() || shape.stroke != null
                && shape.stroke.isStateful();
        shape.strokeWidth = values.getFloat(4, 0);
        shape.strokeAlpha = values.getFloat(5, 1);
        shape.fillAlpha = values.getFloat(6, 1);
        shape.trimPathStart = values.getFloat(7, 0);
        shape.trimPathEnd = values.getFloat(8, 1);
        shape.trimPathOffset = values.getFloat(9, 0);
        shape.cap = values.getInt(10, 0);
        shape.join = values.getInt(11, 0);
        shape.miter = values.getFloat(12, 4);
        shape.isEvenOdd = values.getInt(13, 0) == 1;
        values.recycle();
        if (shape.name != null) {
            names.put(shape.name, shape);
        }
        return shape;
    }

    @Override
    public void draw(Canvas canvas) {
        Rect bounds = getBounds();
        if (bounds.isEmpty()) {
            return;
        }
        float shown = alpha / 255f * rootAlpha;
        ColorFilter used = filter == null ? tint(tint, tintMode, getState()) : filter;
        boolean needsLayer = shown < 1 && root.parts.size() > 1;
        if (needsLayer) {
            canvas.saveLayerAlpha(new RectF(bounds), Math.round(shown * 255));
            shown = 1;
        } else {
            canvas.save();
        }
        canvas.translate(bounds.left, bounds.top);
        if (isMirrored && getLayoutDirection() == 1) {
            canvas.translate(bounds.width(), 0);
            canvas.scale(-1, 1);
        }
        canvas.clipRect(0, 0, bounds.width(), bounds.height());
        canvas.scale(bounds.width() / viewWidth, bounds.height() / viewHeight);
        draw(canvas, root, shown, used);
        canvas.restore();
    }

    private void draw(Canvas canvas, Group group, float shown, ColorFilter used) {
        canvas.save();
        if (group != root) {
            Matrix matrix = new Matrix();
            matrix.postTranslate(-group.pivotX, -group.pivotY);
            matrix.postScale(group.scaleX, group.scaleY);
            matrix.postRotate(group.rotation);
            matrix.postTranslate(group.translateX + group.pivotX, group.translateY + group.pivotY);
            canvas.concat(matrix);
        }
        for (Object part : group.parts) {
            if (part instanceof Group) {
                draw(canvas, (Group) part, shown, used);
                continue;
            }
            Shape shape = (Shape) part;
            Path path = shape.path();
            if (shape.isClip) {
                canvas.clipPath(path);
                continue;
            }
            int[] states = getState();
            int fill = shape.fill == null ? shape.fillColor : shape.fill.getColorForState(states, 0);
            int stroke = shape.stroke == null ? shape.strokeColor : shape.stroke.getColorForState(states, 0);
            if (shape.fillShader != null || fill >>> 24 != 0) {
                Paint paint = paint(fill, shape.fillShader, shape.fillAlpha * shown, used);
                canvas.drawPath(path, paint);
            }
            if (shape.strokeWidth > 0 && (shape.strokeShader != null || stroke >>> 24 != 0)) {
                Paint paint = paint(stroke, shape.strokeShader, shape.strokeAlpha * shown, used);
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(shape.strokeWidth);
                paint.setStrokeCap(Paint.Cap.values()[shape.cap]);
                paint.setStrokeJoin(Paint.Join.values()[shape.join]);
                paint.setStrokeMiter(shape.miter);
                canvas.drawPath(path, paint);
            }
        }
        canvas.restore();
    }

    private static Paint paint(int color, Shader shader, float share, ColorFilter filter) {
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setColor(shader == null ? color : 0xFF000000);
        paint.setShader(shader);
        paint.setAlpha(Math.round(paint.getAlpha() * share));
        paint.setColorFilter(filter);
        return paint;
    }

    @Override
    public void setAlpha(int alpha) {
        if (this.alpha != alpha) {
            this.alpha = alpha;
            invalidateSelf();
        }
    }

    @Override
    public int getAlpha() {
        return alpha;
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        this.filter = filter;
        invalidateSelf();
    }

    @Override
    public ColorFilter getColorFilter() {
        return filter;
    }

    @Override
    public void setTintList(ColorStateList colors) {
        tint = colors;
        invalidateSelf();
    }

    @Override
    public void setTintMode(PorterDuff.Mode mode) {
        tintMode = mode;
        invalidateSelf();
    }

    @Override
    public void setAutoMirrored(boolean isOn) {
        isMirrored = isOn;
        invalidateSelf();
    }

    @Override
    public boolean isAutoMirrored() {
        return isMirrored;
    }

    @Override
    public boolean isStateful() {
        return hasStates || tint != null && tint.isStateful();
    }

    @Override
    protected boolean onStateChange(int[] states) {
        if (isStateful()) {
            invalidateSelf();
            return true;
        }
        return false;
    }

    @Override
    public int getIntrinsicWidth() {
        return Math.round(width);
    }

    @Override
    public int getIntrinsicHeight() {
        return Math.round(height);
    }

    @Override
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}

package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.DashPathEffect;
import android.graphics.LinearGradient;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.graphics.RadialGradient;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.SweepGradient;
import android.util.AttributeSet;
import android.util.TypedValue;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** A simple shape with a color or a gradient, and maybe a line around it. */
public class GradientDrawable extends Drawable {
    public static final int RECTANGLE = 0;
    public static final int OVAL = 1;
    public static final int LINE = 2;
    public static final int RING = 3;
    public static final int LINEAR_GRADIENT = 0;
    public static final int RADIAL_GRADIENT = 1;
    public static final int SWEEP_GRADIENT = 2;

    public enum Orientation {
        TOP_BOTTOM, TR_BL, RIGHT_LEFT, BR_TL, BOTTOM_TOP, BL_TR, LEFT_RIGHT, TL_BR
    }

    private int shape = RECTANGLE;
    private float radius;
    private float[] radii;
    private ColorStateList solid;
    private int[] colors;
    private float[] places;
    private int gradient = LINEAR_GRADIENT;
    private Orientation orientation = Orientation.TOP_BOTTOM;
    private float centerX = 0.5f;
    private float centerY = 0.5f;
    private float gradientRadius = 0.5f;
    /** Whether the radius of the gradient is a part of the width, not a size. */
    private boolean isPart = true;
    private int strokeWidth = -1;
    private ColorStateList strokeColors;
    private float dashWidth;
    private float dashGap;
    private int width = -1;
    private int height = -1;
    private Rect padding;
    private int innerRadius = -1;
    private float innerRatio = 3;
    private int thickness = -1;
    private float thicknessRatio = 9;
    private boolean usesLevel;
    private int alpha = 255;
    private ColorFilter filter;
    private ColorStateList tint;
    private PorterDuff.Mode tintMode;
    private Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private Paint stroke;
    private boolean isReady;

    public GradientDrawable() {
    }

    public GradientDrawable(Orientation orientation, int[] colors) {
        this.orientation = orientation;
        setColors(colors);
    }

    @Override
    protected Drawable copy() {
        GradientDrawable copy = (GradientDrawable) super.copy();
        copy.fill = new Paint(Paint.ANTI_ALIAS_FLAG);
        copy.stroke = null;
        copy.isReady = false;
        copy.radii = radii == null ? null : radii.clone();
        copy.padding = padding == null ? null : new Rect(padding);
        return copy;
    }

    private void change() {
        isReady = false;
        invalidateSelf();
    }

    public void setShape(int shape) {
        this.shape = shape;
        change();
    }

    public int getShape() {
        return shape;
    }

    public void setCornerRadius(float radius) {
        this.radius = Math.max(0, radius);
        radii = null;
        change();
    }

    public float getCornerRadius() {
        return radius;
    }

    public void setCornerRadii(float[] radii) {
        this.radii = radii == null ? null : radii.clone();
        change();
    }

    public float[] getCornerRadii() {
        return radii == null ? null : radii.clone();
    }

    public void setColor(int color) {
        setColor(ColorStateList.valueOf(color));
    }

    public void setColor(ColorStateList colors) {
        solid = colors;
        this.colors = null;
        change();
    }

    public ColorStateList getColor() {
        return solid;
    }

    public void setColors(int[] colors) {
        setColors(colors, null);
    }

    public void setColors(int[] colors, float[] places) {
        this.colors = colors != null && colors.length == 1 ? new int[] {colors[0], colors[0]} : colors;
        this.places = places;
        solid = null;
        change();
    }

    public int[] getColors() {
        return colors == null ? null : colors.clone();
    }

    public void setGradientType(int gradient) {
        this.gradient = gradient;
        change();
    }

    public int getGradientType() {
        return gradient;
    }

    public void setGradientCenter(float x, float y) {
        centerX = x;
        centerY = y;
        change();
    }

    public float getGradientCenterX() {
        return centerX;
    }

    public float getGradientCenterY() {
        return centerY;
    }

    public void setGradientRadius(float radius) {
        gradientRadius = radius;
        isPart = false;
        change();
    }

    public float getGradientRadius() {
        return gradientRadius;
    }

    public void setOrientation(Orientation orientation) {
        this.orientation = orientation;
        change();
    }

    public Orientation getOrientation() {
        return orientation;
    }

    public void setStroke(int width, int color) {
        setStroke(width, ColorStateList.valueOf(color), 0, 0);
    }

    public void setStroke(int width, ColorStateList colors) {
        setStroke(width, colors, 0, 0);
    }

    public void setStroke(int width, int color, float dash, float gap) {
        setStroke(width, ColorStateList.valueOf(color), dash, gap);
    }

    public void setStroke(int width, ColorStateList colors, float dash, float gap) {
        strokeWidth = width;
        strokeColors = colors;
        dashWidth = dash;
        dashGap = gap;
        change();
    }

    public void setSize(int width, int height) {
        this.width = width;
        this.height = height;
        change();
    }

    public void setPadding(int left, int top, int right, int bottom) {
        padding = new Rect(left, top, right, bottom);
        change();
    }

    public void setUseLevel(boolean isOn) {
        usesLevel = isOn;
        change();
    }

    public void setInnerRadius(int radius) {
        innerRadius = radius;
        change();
    }

    public void setInnerRadiusRatio(float ratio) {
        innerRatio = ratio;
        change();
    }

    public void setThickness(int thickness) {
        this.thickness = thickness;
        change();
    }

    public void setThicknessRatio(float ratio) {
        thicknessRatio = ratio;
        change();
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.shape,
            android.R.attr.innerRadius, android.R.attr.innerRadiusRatio, android.R.attr.thickness,
            android.R.attr.thicknessRatio, android.R.attr.useLevel, android.R.attr.tint, android.R.attr.tintMode});
        shape = values.getInt(0, RECTANGLE);
        innerRadius = values.getDimensionPixelSize(1, -1);
        innerRatio = values.getFloat(2, 3);
        thickness = values.getDimensionPixelSize(3, -1);
        thicknessRatio = values.getFloat(4, 9);
        usesLevel = values.getBoolean(5, shape == RING);
        tint = values.getColorStateList(6);
        tintMode = tintMode(values.getInt(7, -1));
        values.recycle();
        int depth = parser.getDepth();
        while (nextInside(parser, depth)) {
            readPart(resources, parser.getName(), attributes, theme);
        }
    }

    private void readPart(Resources resources, String name, AttributeSet attributes, Resources.Theme theme) {
        TypedArray values;
        switch (name) {
            case "size":
                values = resources.obtain(theme, attributes, new int[] {android.R.attr.width,
                    android.R.attr.height});
                width = values.getDimensionPixelSize(0, -1);
                height = values.getDimensionPixelSize(1, -1);
                break;
            case "padding":
                values = resources.obtain(theme, attributes, new int[] {android.R.attr.left, android.R.attr.top,
                    android.R.attr.right, android.R.attr.bottom});
                padding = new Rect(values.getDimensionPixelOffset(0, 0), values.getDimensionPixelOffset(1, 0),
                        values.getDimensionPixelOffset(2, 0), values.getDimensionPixelOffset(3, 0));
                break;
            case "solid":
                values = resources.obtain(theme, attributes, new int[] {android.R.attr.color});
                solid = values.getColorStateList(0);
                break;
            case "stroke":
                values = resources.obtain(theme, attributes, new int[] {android.R.attr.width, android.R.attr.color,
                    android.R.attr.dashWidth, android.R.attr.dashGap});
                strokeWidth = values.getDimensionPixelSize(0, 0);
                strokeColors = values.getColorStateList(1);
                dashWidth = values.getDimension(2, 0);
                dashGap = values.getDimension(3, 0);
                break;
            case "corners":
                values = resources.obtain(theme, attributes, new int[] {android.R.attr.radius,
                    android.R.attr.topLeftRadius, android.R.attr.topRightRadius, android.R.attr.bottomRightRadius,
                    android.R.attr.bottomLeftRadius});
                radius = values.getDimension(0, 0);
                float[] all = new float[8];
                boolean isDifferent = false;
                for (int i = 0; i < 4; i++) {
                    all[2 * i] = values.getDimension(i + 1, radius);
                    all[2 * i + 1] = all[2 * i];
                    isDifferent |= all[2 * i] != radius;
                }
                radii = isDifferent ? all : null;
                break;
            case "gradient":
                readGradient(resources, attributes, theme);
                return;
            default:
                return;
        }
        values.recycle();
    }

    private void readGradient(Resources resources, AttributeSet attributes, Resources.Theme theme) {
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.type,
            android.R.attr.startColor, android.R.attr.centerColor, android.R.attr.endColor, android.R.attr.angle,
            android.R.attr.centerX, android.R.attr.centerY, android.R.attr.gradientRadius});
        gradient = values.getInt(0, LINEAR_GRADIENT);
        int start = values.getColor(1, 0);
        int end = values.getColor(3, 0);
        centerX = part(values, 5);
        centerY = part(values, 6);
        if (values.hasValue(2)) {
            colors = new int[] {start, values.getColor(2, 0), end};
            places = new float[] {0, centerX != 0.5f ? centerX : centerY, 1};
        } else {
            colors = new int[] {start, end};
        }
        int angle = ((int) values.getFloat(4, 0) % 360 + 360) % 360;
        Orientation[] turned = {Orientation.LEFT_RIGHT, Orientation.BL_TR, Orientation.BOTTOM_TOP, Orientation.BR_TL,
            Orientation.RIGHT_LEFT, Orientation.TR_BL, Orientation.TOP_BOTTOM, Orientation.TL_BR};
        orientation = turned[angle / 45];
        if (values.hasValue(7)) {
            isPart = values.getType(7) == TypedValue.TYPE_FRACTION;
            gradientRadius = isPart ? values.getFraction(7, 1, 1, 0.5f) : values.getDimension(7, 0);
        }
        values.recycle();
    }

    private static float part(TypedArray values, int index) {
        return values.getType(index) == TypedValue.TYPE_FRACTION ? values.getFraction(index, 1, 1, 0.5f)
                : values.getFloat(index, 0.5f);
    }

    private static int mix(int color, int alpha) {
        return color & 0xFFFFFF | (color >>> 24) * (alpha + (alpha >> 7)) >> 8 << 24;
    }

    /** The area without the half of the line that would be outside. */
    private RectF area() {
        RectF area = new RectF(getBounds());
        if (strokeWidth > 0 && strokeColors != null) {
            area.inset(strokeWidth / 2f, strokeWidth / 2f);
        }
        return area;
    }

    private void prepare() {
        if (isReady) {
            return;
        }
        isReady = true;
        int[] states = getState();
        RectF area = area();
        if (colors != null) {
            fill.setColor(mix(0xFF000000, alpha));
            fill.setShader(shader(area));
        } else {
            fill.setShader(null);
            fill.setColor(solid == null ? 0 : mix(solid.getColorForState(states, solid.getDefaultColor()), alpha));
        }
        ColorFilter used = filter == null ? tint(tint, tintMode, states) : filter;
        fill.setColorFilter(used);
        if (strokeWidth > 0 && strokeColors != null) {
            stroke = new Paint(Paint.ANTI_ALIAS_FLAG);
            stroke.setStyle(Paint.Style.STROKE);
            stroke.setStrokeWidth(strokeWidth);
            stroke.setColor(mix(strokeColors.getColorForState(states, strokeColors.getDefaultColor()), alpha));
            stroke.setColorFilter(used);
            if (dashWidth > 0) {
                stroke.setPathEffect(new DashPathEffect(new float[] {dashWidth, dashGap}, 0));
            }
        } else {
            stroke = null;
        }
    }

    private Shader shader(RectF area) {
        float level = usesLevel ? getLevel() / 10000f : 1;
        float x = area.left + area.width() * centerX;
        float y = area.top + area.height() * centerY;
        if (gradient == RADIAL_GRADIENT) {
            float size = isPart ? gradientRadius * Math.min(area.width(), area.height()) : gradientRadius;
            return new RadialGradient(x, y, Math.max(0.001f, size * level), colors, places, Shader.TileMode.CLAMP);
        }
        if (gradient == SWEEP_GRADIENT) {
            return new SweepGradient(x, y, colors, places);
        }
        int turn = orientation.ordinal();
        boolean goesLeft = turn >= 1 && turn <= 3;
        boolean goesRight = turn >= 5;
        boolean goesUp = turn >= 3 && turn <= 5;
        boolean goesDown = turn <= 1 || turn == 7;
        float width = area.width() * level;
        float height = area.height() * level;
        float fromX = goesLeft ? area.left + width : area.left;
        float toX = goesLeft ? area.left : goesRight ? area.left + width : area.left;
        float fromY = goesUp ? area.top + height : area.top;
        float toY = goesUp ? area.top : goesDown ? area.top + height : area.top;
        return new LinearGradient(fromX, fromY, toX, toY, colors, places, Shader.TileMode.CLAMP);
    }

    private Path outline(RectF area) {
        Path path = new Path();
        path.addRoundRect(area, radii, Path.Direction.CW);
        return path;
    }

    private Path ring(RectF area) {
        float center = area.width();
        float wide = thickness >= 0 ? thickness : center / thicknessRatio;
        float inside = innerRadius >= 0 ? innerRadius : center / innerRatio;
        float x = area.centerX();
        float y = area.centerY();
        RectF inner = new RectF(x - inside, y - inside, x + inside, y + inside);
        RectF outer = new RectF(inner);
        outer.inset(-wide, -wide);
        Path path = new Path();
        float sweep = usesLevel ? 360f * getLevel() / 10000 : 360;
        if (sweep >= 360) {
            path.addOval(outer, Path.Direction.CW);
            path.addOval(inner, Path.Direction.CCW);
        } else if (sweep > 0) {
            path.arcTo(outer, 0, sweep, true);
            path.arcTo(inner, sweep, -sweep, false);
            path.close();
        }
        return path;
    }

    @Override
    public void draw(Canvas canvas) {
        prepare();
        RectF area = area();
        boolean isFilled = colors != null || fill.getAlpha() != 0;
        if (area.isEmpty() && shape != LINE) {
            return;
        }
        switch (shape) {
            case LINE:
                if (stroke != null) {
                    float y = area.centerY();
                    canvas.drawLine(area.left - strokeWidth / 2f, y, area.right + strokeWidth / 2f, y, stroke);
                }
                break;
            case OVAL:
                if (isFilled) {
                    canvas.drawOval(area, fill);
                }
                if (stroke != null) {
                    canvas.drawOval(area, stroke);
                }
                break;
            case RING:
                Path ring = ring(area);
                if (isFilled) {
                    canvas.drawPath(ring, fill);
                }
                if (stroke != null) {
                    canvas.drawPath(ring, stroke);
                }
                break;
            default:
                float round = Math.min(radius, Math.min(area.width(), area.height()) / 2);
                Path path = radii == null ? null : outline(area);
                for (Paint paint : new Paint[] {isFilled ? fill : null, stroke}) {
                    if (paint == null) {
                        continue;
                    }
                    if (path != null) {
                        canvas.drawPath(path, paint);
                    } else if (round > 0) {
                        canvas.drawRoundRect(area, round, round, paint);
                    } else {
                        canvas.drawRect(area, paint);
                    }
                }
        }
    }

    @Override
    protected void onBoundsChange(Rect bounds) {
        isReady = false;
    }

    @Override
    protected boolean onLevelChange(int level) {
        if (usesLevel) {
            change();
        }
        return usesLevel;
    }

    @Override
    public boolean isStateful() {
        return solid != null && solid.isStateful() || strokeColors != null && strokeColors.isStateful()
                || tint != null && tint.isStateful();
    }

    @Override
    protected boolean onStateChange(int[] states) {
        if (isStateful()) {
            change();
            return true;
        }
        return false;
    }

    @Override
    public void setAlpha(int alpha) {
        if (this.alpha != alpha) {
            this.alpha = alpha;
            change();
        }
    }

    @Override
    public int getAlpha() {
        return alpha;
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        this.filter = filter;
        change();
    }

    @Override
    public ColorFilter getColorFilter() {
        return filter;
    }

    @Override
    public void setTintList(ColorStateList colors) {
        tint = colors;
        change();
    }

    @Override
    public void setTintMode(PorterDuff.Mode mode) {
        tintMode = mode;
        change();
    }

    @Override
    public int getIntrinsicWidth() {
        return width;
    }

    @Override
    public int getIntrinsicHeight() {
        return height;
    }

    @Override
    public boolean getPadding(Rect result) {
        if (padding == null) {
            return super.getPadding(result);
        }
        result.set(padding);
        return true;
    }

    @Override
    public int getOpacity() {
        boolean isWhole = shape == RECTANGLE && radius == 0 && radii == null && alpha == 255 && solid != null
                && solid.isOpaque() && tint == null && filter == null && strokeWidth <= 0;
        return isWhole ? PixelFormat.OPAQUE : PixelFormat.TRANSLUCENT;
    }

    @Override
    public void getOutline(Outline outline) {
        Rect bounds = getBounds();
        prepare();
        if (shape == OVAL) {
            outline.setOval(bounds);
        } else if (shape == RECTANGLE && radii != null) {
            outline.setPath(outline(new RectF(bounds)));
        } else if (shape == RECTANGLE) {
            outline.setRoundRect(bounds, Math.min(radius, Math.min(bounds.width(), bounds.height()) / 2f));
        } else {
            super.getOutline(outline);
            return;
        }
        boolean isOpaque = colors != null || solid != null && solid.isOpaque();
        outline.setAlpha(isOpaque ? alpha / 255f : 0);
    }
}

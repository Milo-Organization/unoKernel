package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.BitmapFactory;
import android.graphics.BlendMode;
import android.graphics.BlendModeColorFilter;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Insets;
import android.graphics.Outline;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.graphics.PorterDuffColorFilter;
import android.graphics.Rect;
import android.graphics.Region;
import android.util.AttributeSet;
import android.util.StateSet;
import android.util.TypedValue;
import java.io.IOException;
import java.io.InputStream;
import java.lang.ref.WeakReference;
import java.util.Arrays;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Something that can be drawn into an area. */
public abstract class Drawable implements Cloneable {
    public interface Callback {
        void invalidateDrawable(Drawable who);

        void scheduleDrawable(Drawable who, Runnable what, long when);

        void unscheduleDrawable(Drawable who, Runnable what);
    }

    public abstract static class ConstantState {
        public abstract Drawable newDrawable();

        public Drawable newDrawable(Resources resources) {
            return newDrawable();
        }

        public Drawable newDrawable(Resources resources, Resources.Theme theme) {
            return newDrawable(resources);
        }

        public abstract int getChangingConfigurations();

        public boolean canApplyTheme() {
            return false;
        }
    }

    /** Makes the same drawable again. */
    private static final class Copy extends ConstantState {
        private final Drawable original;

        Copy(Drawable original) {
            this.original = original;
        }

        @Override
        public Drawable newDrawable() {
            return original.copy();
        }

        @Override
        public int getChangingConfigurations() {
            return 0;
        }
    }

    private Rect bounds = new Rect();
    private int[] states = StateSet.WILD_CARD;
    private int level;
    private int direction;
    private boolean isVisible = true;
    private WeakReference<Callback> callback;

    /** The same drawable once more. Kinds that hold more than numbers copy that too. */
    protected Drawable copy() {
        try {
            Drawable copy = (Drawable) clone();
            copy.bounds = new Rect(bounds);
            copy.callback = null;
            return copy;
        } catch (CloneNotSupportedException error) {
            throw new AssertionError(error);
        }
    }

    public abstract void draw(Canvas canvas);

    public abstract void setAlpha(int alpha);

    public abstract void setColorFilter(ColorFilter filter);

    public abstract int getOpacity();

    public int getAlpha() {
        return 255;
    }

    public ColorFilter getColorFilter() {
        return null;
    }

    public void setColorFilter(int color, PorterDuff.Mode mode) {
        setColorFilter(new PorterDuffColorFilter(color, mode));
    }

    public void clearColorFilter() {
        setColorFilter(null);
    }

    public void setTint(int color) {
        setTintList(ColorStateList.valueOf(color));
    }

    public void setTintList(ColorStateList colors) {
    }

    public void setTintMode(PorterDuff.Mode mode) {
    }

    public void setTintBlendMode(BlendMode mode) {
        setTintMode(mode == null ? null : modeOf(mode));
    }

    public static PorterDuff.Mode modeOf(BlendMode mode) {
        try {
            return PorterDuff.Mode.valueOf(mode == BlendMode.PLUS ? "ADD" : mode == BlendMode.MODULATE ? "MULTIPLY"
                    : mode.name());
        } catch (IllegalArgumentException error) {
            return PorterDuff.Mode.SRC_IN;
        }
    }

    /** What colors a picture the way a theme wants it. */
    static ColorFilter tint(ColorStateList colors, PorterDuff.Mode mode, int[] states) {
        return colors == null ? null : new PorterDuffColorFilter(colors.getColorForState(states,
                colors.getDefaultColor()), mode == null ? PorterDuff.Mode.SRC_IN : mode);
    }

    /** Reads how a tint is mixed, as it stands in XML. */
    public static PorterDuff.Mode tintMode(int number) {
        switch (number) {
            case 3:
                return PorterDuff.Mode.SRC_OVER;
            case 9:
                return PorterDuff.Mode.SRC_ATOP;
            case 14:
                return PorterDuff.Mode.MULTIPLY;
            case 15:
                return PorterDuff.Mode.SCREEN;
            case 16:
                return PorterDuff.Mode.ADD;
            default:
                return PorterDuff.Mode.SRC_IN;
        }
    }

    public void setDither(boolean isOn) {
    }

    public void setFilterBitmap(boolean isOn) {
    }

    public boolean isFilterBitmap() {
        return true;
    }

    public void setAutoMirrored(boolean isOn) {
    }

    public boolean isAutoMirrored() {
        return false;
    }

    // Where it is.

    public void setBounds(int left, int top, int right, int bottom) {
        if (bounds.left != left || bounds.top != top || bounds.right != right || bounds.bottom != bottom) {
            if (!bounds.isEmpty()) {
                invalidateSelf();
            }
            bounds.set(left, top, right, bottom);
            onBoundsChange(bounds);
        }
    }

    public void setBounds(Rect bounds) {
        setBounds(bounds.left, bounds.top, bounds.right, bounds.bottom);
    }

    public final void copyBounds(Rect result) {
        result.set(bounds);
    }

    public final Rect copyBounds() {
        return new Rect(bounds);
    }

    public final Rect getBounds() {
        return bounds;
    }

    public Rect getDirtyBounds() {
        return bounds;
    }

    protected void onBoundsChange(Rect bounds) {
    }

    /** Whether it also draws outside of its view. */
    public boolean isProjected() {
        return false;
    }

    public int getIntrinsicWidth() {
        return -1;
    }

    public int getIntrinsicHeight() {
        return -1;
    }

    public int getMinimumWidth() {
        return Math.max(0, getIntrinsicWidth());
    }

    public int getMinimumHeight() {
        return Math.max(0, getIntrinsicHeight());
    }

    public boolean getPadding(Rect padding) {
        padding.set(0, 0, 0, 0);
        return false;
    }

    public Insets getOpticalInsets() {
        return Insets.NONE;
    }

    public void getOutline(Outline outline) {
        outline.setRect(bounds);
        outline.setAlpha(0);
    }

    public Region getTransparentRegion() {
        return null;
    }

    // What changes it.

    public final void setCallback(Callback callback) {
        this.callback = callback == null ? null : new WeakReference<>(callback);
    }

    public Callback getCallback() {
        return callback == null ? null : callback.get();
    }

    public void invalidateSelf() {
        Callback to = getCallback();
        if (to != null) {
            to.invalidateDrawable(this);
        }
    }

    public void scheduleSelf(Runnable what, long when) {
        Callback to = getCallback();
        if (to != null) {
            to.scheduleDrawable(this, what, when);
        }
    }

    public void unscheduleSelf(Runnable what) {
        Callback to = getCallback();
        if (to != null) {
            to.unscheduleDrawable(this, what);
        }
    }

    public boolean isStateful() {
        return false;
    }

    public boolean hasFocusStateSpecified() {
        return false;
    }

    public boolean setState(int[] states) {
        if (Arrays.equals(this.states, states)) {
            return false;
        }
        this.states = states;
        return onStateChange(states);
    }

    public int[] getState() {
        return states;
    }

    protected boolean onStateChange(int[] states) {
        return false;
    }

    public final boolean setLevel(int level) {
        if (this.level == level) {
            return false;
        }
        this.level = level;
        return onLevelChange(level);
    }

    public final int getLevel() {
        return level;
    }

    protected boolean onLevelChange(int level) {
        return false;
    }

    public final boolean setLayoutDirection(int direction) {
        if (this.direction == direction) {
            return false;
        }
        this.direction = direction;
        return onLayoutDirectionChanged(direction);
    }

    public int getLayoutDirection() {
        return direction;
    }

    public boolean onLayoutDirectionChanged(int direction) {
        return false;
    }

    public boolean setVisible(boolean isVisible, boolean restarts) {
        boolean hasChanged = this.isVisible != isVisible;
        if (hasChanged) {
            this.isVisible = isVisible;
            invalidateSelf();
        }
        return hasChanged;
    }

    public final boolean isVisible() {
        return isVisible;
    }

    public void jumpToCurrentState() {
    }

    public Drawable getCurrent() {
        return this;
    }

    public void setHotspot(float x, float y) {
    }

    public void setHotspotBounds(int left, int top, int right, int bottom) {
    }

    public void getHotspotBounds(Rect result) {
        result.set(bounds);
    }

    public void applyTheme(Resources.Theme theme) {
    }

    public boolean canApplyTheme() {
        return false;
    }

    public void setChangingConfigurations(int configurations) {
    }

    public int getChangingConfigurations() {
        return 0;
    }

    public Drawable mutate() {
        return this;
    }

    public ConstantState getConstantState() {
        return new Copy(this);
    }

    public static int resolveOpacity(int one, int two) {
        return one == two ? one : one == PixelFormat.TRANSLUCENT || two == PixelFormat.TRANSLUCENT
                ? PixelFormat.TRANSLUCENT : one == PixelFormat.TRANSPARENT || two == PixelFormat.TRANSPARENT
                ? PixelFormat.TRANSLUCENT : PixelFormat.OPAQUE;
    }

    // Where it comes from.

    public static Drawable createFromStream(InputStream stream, String name) {
        android.graphics.Bitmap bitmap = stream == null ? null : BitmapFactory.decodeStream(stream);
        return bitmap == null ? null : new BitmapDrawable(null, bitmap);
    }

    public static Drawable createFromResourceStream(Resources resources, TypedValue value, InputStream stream,
            String name) {
        return createFromStream(stream, name);
    }

    public static Drawable createFromPath(String path) {
        android.graphics.Bitmap bitmap = path == null ? null : BitmapFactory.decodeFile(path);
        return bitmap == null ? null : new BitmapDrawable(null, bitmap);
    }

    public static Drawable createFromXml(Resources resources, XmlPullParser parser) throws XmlPullParserException,
            IOException {
        return createFromXml(resources, parser, null);
    }

    public static Drawable createFromXml(Resources resources, XmlPullParser parser, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        int event = parser.getEventType();
        while (event != XmlPullParser.START_TAG && event != XmlPullParser.END_DOCUMENT) {
            event = parser.next();
        }
        if (event != XmlPullParser.START_TAG) {
            throw new XmlPullParserException("No start tag found");
        }
        return createFromXmlInner(resources, parser, android.util.Xml.asAttributeSet(parser), theme);
    }

    public static Drawable createFromXmlInner(Resources resources, XmlPullParser parser, AttributeSet attributes)
            throws XmlPullParserException, IOException {
        return createFromXmlInner(resources, parser, attributes, null);
    }

    public static Drawable createFromXmlInner(Resources resources, XmlPullParser parser, AttributeSet attributes,
            Resources.Theme theme) throws XmlPullParserException, IOException {
        Drawable drawable = make(parser.getName(), attributes);
        drawable.inflate(resources, parser, attributes, theme);
        return drawable;
    }

    private static Drawable make(String name, AttributeSet attributes) throws XmlPullParserException {
        switch (name) {
            case "selector":
                return new StateListDrawable();
            case "animated-selector":
                return new AnimatedStateListDrawable();
            case "level-list":
                return new LevelListDrawable();
            case "layer-list":
                return new LayerDrawable();
            case "transition":
                return new TransitionDrawable();
            case "ripple":
                return new RippleDrawable();
            case "adaptive-icon":
                return new AdaptiveIconDrawable();
            case "color":
                return new ColorDrawable();
            case "shape":
                return new GradientDrawable();
            case "vector":
                return new VectorDrawable();
            case "animated-vector":
                return new AnimatedVectorDrawable();
            case "scale":
                return new ScaleDrawable();
            case "clip":
                return new ClipDrawable();
            case "rotate":
                return new RotateDrawable();
            case "animated-rotate":
                return new uno.CircleDrawable.Turning();
            case "animation-list":
                return new AnimationDrawable();
            case "inset":
                return new InsetDrawable();
            case "bitmap":
                return new BitmapDrawable();
            case "nine-patch":
                return new NinePatchDrawable();
            case "circle":
                return new uno.CircleDrawable();
            default:
                String className = name.equals("drawable") || name.equals("class") ? attributes.getAttributeValue(
                        null, "class") : name;
                try {
                    return (Drawable) Class.forName(className).newInstance();
                } catch (ReflectiveOperationException | NullPointerException error) {
                    throw new XmlPullParserException("invalid drawable tag " + name);
                }
        }
    }

    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes)
            throws XmlPullParserException, IOException {
        inflate(resources, parser, attributes, null);
    }

    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.visible});
        isVisible = values.getBoolean(0, true);
        values.recycle();
    }

    /** Reads the drawable that is inside of the element here. Null if there is none. */
    static Drawable inside(Resources resources, XmlPullParser parser, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        int event = parser.next();
        while (event == XmlPullParser.TEXT) {
            event = parser.next();
        }
        return event != XmlPullParser.START_TAG ? null : createFromXmlInner(resources, parser,
                android.util.Xml.asAttributeSet(parser), theme);
    }

    /** Goes to the next element right inside of one that began at a depth. False if there is no other. */
    static boolean nextInside(XmlPullParser parser, int depth) throws XmlPullParserException, IOException {
        for (int event = parser.next(); event != XmlPullParser.END_DOCUMENT; event = parser.next()) {
            if (event == XmlPullParser.END_TAG && parser.getDepth() <= depth) {
                return false;
            }
            if (event == XmlPullParser.START_TAG && parser.getDepth() == depth + 1) {
                return true;
            }
        }
        return false;
    }
}

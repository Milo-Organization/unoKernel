package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PorterDuff;
import android.graphics.PorterDuffXfermode;
import android.graphics.Rect;
import android.graphics.RectF;
import android.os.SystemClock;
import android.util.AttributeSet;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Shows where something was touched: a circle that grows and then goes away. */
public class RippleDrawable extends LayerDrawable {
    public static final int RADIUS_AUTO = -1;
    private static final int GROW = 225;
    private static final int LEAVE = 180;

    private ColorStateList colors = ColorStateList.valueOf(0x33808080);
    private int radius = RADIUS_AUTO;
    private float x;
    private float y;
    private boolean hasPlace;
    private long pressed = -1;
    private long released = -1;
    private boolean isPressed;
    private boolean isMarked;
    private float touchX;
    private float touchY;

    RippleDrawable() {
    }

    public RippleDrawable(ColorStateList colors, Drawable content, Drawable mask) {
        this.colors = colors;
        if (content != null) {
            addLayer(content);
        }
        if (mask != null) {
            setId(addLayer(mask), android.R.id.mask);
        }
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.color,
            android.R.attr.radius});
        ColorStateList found = values.getColorStateList(0);
        colors = found == null ? colors : found;
        radius = values.getDimensionPixelSize(1, radius);
        values.recycle();
        super.inflate(resources, parser, attributes, theme);
        setPaddingMode(PADDING_MODE_STACK);
    }

    public void setColor(ColorStateList colors) {
        this.colors = colors;
        invalidateSelf();
    }

    public void setRadius(int radius) {
        this.radius = radius;
        invalidateSelf();
    }

    public int getRadius() {
        return radius;
    }

    public void setEffectColor(ColorStateList colors) {
    }

    private Drawable mask() {
        return findDrawableByLayerId(android.R.id.mask);
    }

    @Override
    public boolean isProjected() {
        return getNumberOfLayers() == 0;
    }

    private float size() {
        Rect bounds = getBounds();
        return radius >= 0 ? radius : (float) Math.hypot(bounds.width() / 2f, bounds.height() / 2f);
    }

    @Override
    public Rect getDirtyBounds() {
        if (!isProjected()) {
            return super.getDirtyBounds();
        }
        Rect bounds = getBounds();
        int size = (int) Math.ceil(size()) + 1;
        return new Rect(bounds.centerX() - size, bounds.centerY() - size, bounds.centerX() + size, bounds.centerY()
                + size);
    }

    @Override
    public void setHotspot(float x, float y) {
        super.setHotspot(x, y);
        this.x = x;
        this.y = y;
        hasPlace = true;
    }

    @Override
    public boolean isStateful() {
        return true;
    }

    @Override
    protected boolean onStateChange(int[] states) {
        boolean hasChanged = super.onStateChange(states);
        boolean isEnabled = false;
        boolean isNowPressed = false;
        boolean isNowMarked = false;
        for (int state : states) {
            isEnabled |= state == android.R.attr.state_enabled;
            isNowPressed |= state == android.R.attr.state_pressed;
            isNowMarked |= state == android.R.attr.state_focused || state == android.R.attr.state_hovered;
        }
        isNowPressed &= isEnabled;
        if (isNowPressed != isPressed) {
            isPressed = isNowPressed;
            long now = SystemClock.uptimeMillis();
            if (isPressed) {
                pressed = now;
                released = -1;
                Rect bounds = getBounds();
                touchX = hasPlace ? x : bounds.exactCenterX();
                touchY = hasPlace ? y : bounds.exactCenterY();
            } else {
                released = now;
            }
            hasChanged = true;
        }
        if (isNowMarked != isMarked) {
            isMarked = isNowMarked;
            hasChanged = true;
        }
        if (hasChanged) {
            invalidateSelf();
        }
        return hasChanged;
    }

    @Override
    public void jumpToCurrentState() {
        super.jumpToCurrentState();
        pressed = isPressed ? 0 : -1;
        released = -1;
        invalidateSelf();
    }

    @Override
    public boolean setVisible(boolean isVisible, boolean restarts) {
        if (!isVisible) {
            pressed = -1;
        }
        return super.setVisible(isVisible, restarts);
    }

    @Override
    public void draw(Canvas canvas) {
        Drawable mask = mask();
        for (int i = 0; i < getNumberOfLayers(); i++) {
            Drawable layer = getDrawable(i);
            if (layer != mask && layer != null) {
                layer.draw(canvas);
            }
        }
        if (pressed < 0 && !isMarked) {
            return;
        }
        long now = SystemClock.uptimeMillis();
        float leaving = released < 0 ? 0 : Math.max(0, now - Math.max(released, pressed + GROW)) / (float) LEAVE;
        if (leaving >= 1) {
            pressed = -1;
            released = -1;
            if (!isMarked) {
                return;
            }
        }
        boolean hasLayer = clip(canvas, mask);
        int color = colors.getColorForState(getState(), colors.getDefaultColor());
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        Rect bounds = getBounds();
        float size = size();
        if (isMarked) {
            paint.setColor(color);
            paint.setAlpha(paint.getAlpha() / 2);
            canvas.drawCircle(bounds.exactCenterX(), bounds.exactCenterY(), size, paint);
        }
        if (pressed >= 0) {
            float share = Math.min(1, (now - pressed) / (float) GROW);
            float eased = 1 - (1 - share) * (1 - share);
            float centerX = touchX + (bounds.exactCenterX() - touchX) * eased;
            float centerY = touchY + (bounds.exactCenterY() - touchY) * eased;
            paint.setColor(color);
            paint.setAlpha(Math.round(paint.getAlpha() * Math.min(1, 0.4f + share) * (1 - leaving)));
            canvas.drawCircle(centerX, centerY, size * (0.3f + 0.7f * eased), paint);
            if (share < 1 || released >= 0) {
                invalidateSelf();
            }
        }
        if (hasLayer) {
            Paint keep = new Paint();
            keep.setXfermode(new PorterDuffXfermode(PorterDuff.Mode.DST_IN));
            canvas.saveLayer(new RectF(bounds), keep);
            (mask == null ? getDrawable(0) : mask).draw(canvas);
            canvas.restore();
        }
        canvas.restore();
    }

    /** Keeps the circle inside of the shape. True if that has to be done afterwards. */
    private boolean clip(Canvas canvas, Drawable mask) {
        Drawable shape = mask != null ? mask : getNumberOfLayers() > 0 ? getDrawable(0) : null;
        if (shape == null) {
            canvas.save();
            return false;
        }
        Outline outline = new Outline();
        shape.getOutline(outline);
        Rect area = new Rect();
        if (outline.getRect(area) && outline.getRadius() <= 0) {
            canvas.save();
            canvas.clipRect(area);
            return false;
        }
        Path path = outline.isEmpty() ? null : outline.toPath();
        if (path != null) {
            canvas.save();
            canvas.clipPath(path);
            return false;
        }
        canvas.saveLayer(new RectF(getBounds()), null);
        return true;
    }

    @Override
    public void getOutline(Outline outline) {
        Drawable mask = mask();
        for (int i = 0; i < getNumberOfLayers(); i++) {
            if (getDrawable(i) != mask && getDrawable(i) != null) {
                getDrawable(i).getOutline(outline);
                return;
            }
        }
    }

    @Override
    public int getOpacity() {
        return android.graphics.PixelFormat.TRANSLUCENT;
    }
}

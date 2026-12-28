package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Outline;
import android.graphics.PorterDuff;
import android.graphics.Rect;
import android.util.AttributeSet;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Shows another drawable, but a bit differently. */
public abstract class DrawableWrapper extends Drawable implements Drawable.Callback {
    private Drawable inner;

    public DrawableWrapper(Drawable inner) {
        setDrawable(inner);
    }

    public void setDrawable(Drawable inner) {
        if (this.inner != null) {
            this.inner.setCallback(null);
        }
        this.inner = inner;
        if (inner != null) {
            inner.setCallback(this);
            inner.setState(getState());
            inner.setLevel(getLevel());
            if (!getBounds().isEmpty()) {
                onBoundsChange(getBounds());
            }
        }
        invalidateSelf();
    }

    public Drawable getDrawable() {
        return inner;
    }

    @Override
    protected Drawable copy() {
        DrawableWrapper copy = (DrawableWrapper) super.copy();
        copy.inner = null;
        copy.setDrawable(inner == null ? null : inner.copy());
        return copy;
    }

    /** Takes the drawable from an attribute or from inside of the element. */
    final void read(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.drawable});
        Drawable found = values.getDrawable(0);
        values.recycle();
        setDrawable(found == null ? inside(resources, parser, theme) : found);
    }

    @Override
    public void invalidateDrawable(Drawable who) {
        invalidateSelf();
    }

    @Override
    public void scheduleDrawable(Drawable who, Runnable what, long when) {
        scheduleSelf(what, when);
    }

    @Override
    public void unscheduleDrawable(Drawable who, Runnable what) {
        unscheduleSelf(what);
    }

    @Override
    public void draw(Canvas canvas) {
        if (inner != null) {
            inner.draw(canvas);
        }
    }

    @Override
    protected void onBoundsChange(Rect bounds) {
        if (inner != null) {
            inner.setBounds(bounds);
        }
    }

    @Override
    public boolean getPadding(Rect padding) {
        return inner == null ? super.getPadding(padding) : inner.getPadding(padding);
    }

    @Override
    public void setAlpha(int alpha) {
        if (inner != null) {
            inner.setAlpha(alpha);
        }
    }

    @Override
    public int getAlpha() {
        return inner == null ? 255 : inner.getAlpha();
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        if (inner != null) {
            inner.setColorFilter(filter);
        }
    }

    @Override
    public ColorFilter getColorFilter() {
        return inner == null ? null : inner.getColorFilter();
    }

    @Override
    public void setTintList(ColorStateList colors) {
        if (inner != null) {
            inner.setTintList(colors);
        }
    }

    @Override
    public void setTintMode(PorterDuff.Mode mode) {
        if (inner != null) {
            inner.setTintMode(mode);
        }
    }

    @Override
    public int getOpacity() {
        return inner == null ? android.graphics.PixelFormat.TRANSPARENT : inner.getOpacity();
    }

    @Override
    public boolean isStateful() {
        return inner != null && inner.isStateful();
    }

    @Override
    protected boolean onStateChange(int[] states) {
        return inner != null && inner.setState(states);
    }

    @Override
    protected boolean onLevelChange(int level) {
        return inner != null && inner.setLevel(level);
    }

    @Override
    public boolean onLayoutDirectionChanged(int direction) {
        return inner != null && inner.setLayoutDirection(direction);
    }

    @Override
    public void jumpToCurrentState() {
        if (inner != null) {
            inner.jumpToCurrentState();
        }
    }

    @Override
    public boolean setVisible(boolean isVisible, boolean restarts) {
        boolean hasChanged = inner != null && inner.setVisible(isVisible, restarts);
        return super.setVisible(isVisible, restarts) | hasChanged;
    }

    @Override
    public void setHotspot(float x, float y) {
        if (inner != null) {
            inner.setHotspot(x, y);
        }
    }

    @Override
    public int getIntrinsicWidth() {
        return inner == null ? -1 : inner.getIntrinsicWidth();
    }

    @Override
    public int getIntrinsicHeight() {
        return inner == null ? -1 : inner.getIntrinsicHeight();
    }

    @Override
    public void getOutline(Outline outline) {
        if (inner != null) {
            inner.getOutline(outline);
        } else {
            super.getOutline(outline);
        }
    }
}

package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Outline;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.graphics.Rect;
import java.util.ArrayList;
import java.util.List;

/** Shows one of several drawables. */
public class DrawableContainer extends Drawable implements Drawable.Callback {
    List<Drawable> all = new ArrayList<>();
    private int index = -1;
    private Drawable current;
    private int alpha = 255;
    private ColorFilter filter;
    private boolean hasFilter;
    private ColorStateList tint;
    private PorterDuff.Mode tintMode;
    boolean hasOnePadding;
    boolean hasOneSize;
    int fadeIn;
    int fadeOut;

    int add(Drawable drawable) {
        all.add(drawable);
        drawable.setVisible(false, true);
        drawable.setCallback(this);
        return all.size() - 1;
    }

    @Override
    protected Drawable copy() {
        DrawableContainer copy = (DrawableContainer) super.copy();
        copy.all = new ArrayList<>();
        for (Drawable each : all) {
            copy.add(each.copy());
        }
        copy.index = -1;
        copy.current = null;
        copy.selectDrawable(index);
        return copy;
    }

    public boolean selectDrawable(int index) {
        if (index == this.index) {
            return false;
        }
        if (current != null) {
            current.setVisible(false, false);
        }
        this.index = index;
        current = index >= 0 && index < all.size() ? all.get(index) : null;
        if (current != null) {
            current.setAlpha(alpha);
            if (hasFilter) {
                current.setColorFilter(filter);
            }
            if (tint != null) {
                current.setTintList(tint);
                current.setTintMode(tintMode);
            }
            current.setVisible(isVisible(), true);
            current.setState(getState());
            current.setLevel(getLevel());
            current.setBounds(getBounds());
            current.setLayoutDirection(getLayoutDirection());
        }
        invalidateSelf();
        return true;
    }

    int current() {
        return index;
    }

    @Override
    public Drawable getCurrent() {
        return current;
    }

    @Override
    public void draw(Canvas canvas) {
        if (current != null) {
            current.draw(canvas);
        }
    }

    public void setEnterFadeDuration(int time) {
        fadeIn = time;
    }

    public void setExitFadeDuration(int time) {
        fadeOut = time;
    }

    @Override
    public void invalidateDrawable(Drawable who) {
        if (who == current) {
            invalidateSelf();
        }
    }

    @Override
    public void scheduleDrawable(Drawable who, Runnable what, long when) {
        if (who == current) {
            scheduleSelf(what, when);
        }
    }

    @Override
    public void unscheduleDrawable(Drawable who, Runnable what) {
        unscheduleSelf(what);
    }

    @Override
    protected void onBoundsChange(Rect bounds) {
        if (current != null) {
            current.setBounds(bounds);
        }
    }

    @Override
    public boolean getPadding(Rect padding) {
        if (hasOnePadding) {
            Rect each = new Rect();
            padding.set(0, 0, 0, 0);
            boolean hasSome = false;
            for (Drawable drawable : all) {
                hasSome |= drawable.getPadding(each);
                padding.set(Math.max(padding.left, each.left), Math.max(padding.top, each.top), Math.max(
                        padding.right, each.right), Math.max(padding.bottom, each.bottom));
            }
            return hasSome;
        }
        return current == null ? super.getPadding(padding) : current.getPadding(padding);
    }

    @Override
    public void setAlpha(int alpha) {
        this.alpha = alpha;
        if (current != null) {
            current.setAlpha(alpha);
        }
    }

    @Override
    public int getAlpha() {
        return alpha;
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        this.filter = filter;
        hasFilter = true;
        if (current != null) {
            current.setColorFilter(filter);
        }
    }

    @Override
    public void setTintList(ColorStateList colors) {
        tint = colors;
        if (current != null) {
            current.setTintList(colors);
        }
    }

    @Override
    public void setTintMode(PorterDuff.Mode mode) {
        tintMode = mode;
        if (current != null) {
            current.setTintMode(mode);
        }
    }

    @Override
    public boolean isStateful() {
        for (Drawable drawable : all) {
            if (drawable.isStateful()) {
                return true;
            }
        }
        return false;
    }

    @Override
    protected boolean onStateChange(int[] states) {
        return current != null && current.setState(states);
    }

    @Override
    protected boolean onLevelChange(int level) {
        return current != null && current.setLevel(level);
    }

    @Override
    public boolean onLayoutDirectionChanged(int direction) {
        return current != null && current.setLayoutDirection(direction);
    }

    @Override
    public void jumpToCurrentState() {
        if (current != null) {
            current.jumpToCurrentState();
        }
    }

    @Override
    public void setHotspot(float x, float y) {
        if (current != null) {
            current.setHotspot(x, y);
        }
    }

    @Override
    public boolean isProjected() {
        return current != null && current.isProjected();
    }

    @Override
    public Rect getDirtyBounds() {
        return current == null ? super.getDirtyBounds() : current.getDirtyBounds();
    }

    @Override
    public boolean setVisible(boolean isVisible, boolean restarts) {
        boolean hasChanged = super.setVisible(isVisible, restarts);
        if (current != null) {
            current.setVisible(isVisible, restarts);
        }
        return hasChanged;
    }

    private int most(boolean isWidth) {
        int most = -1;
        for (Drawable drawable : all) {
            most = Math.max(most, isWidth ? drawable.getIntrinsicWidth() : drawable.getIntrinsicHeight());
        }
        return most;
    }

    @Override
    public int getIntrinsicWidth() {
        return hasOneSize ? most(true) : current == null ? -1 : current.getIntrinsicWidth();
    }

    @Override
    public int getIntrinsicHeight() {
        return hasOneSize ? most(false) : current == null ? -1 : current.getIntrinsicHeight();
    }

    @Override
    public int getOpacity() {
        return current == null || !current.isVisible() ? PixelFormat.TRANSPARENT : current.getOpacity();
    }

    @Override
    public void getOutline(Outline outline) {
        if (current != null) {
            current.getOutline(outline);
        }
    }
}

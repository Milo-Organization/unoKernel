package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Outline;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.graphics.Rect;
import android.util.AttributeSet;
import android.view.Gravity;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Several drawables on top of each other. */
public class LayerDrawable extends Drawable implements Drawable.Callback {
    public static final int PADDING_MODE_NEST = 0;
    public static final int PADDING_MODE_STACK = 1;
    public static final int INSET_UNDEFINED = Integer.MIN_VALUE;

    static final class Layer implements Cloneable {
        Drawable drawable;
        int id = -1;
        int left;
        int top;
        int right;
        int bottom;
        int start = INSET_UNDEFINED;
        int end = INSET_UNDEFINED;
        int width = -1;
        int height = -1;
        int gravity;

        Layer copy() {
            try {
                Layer copy = (Layer) clone();
                copy.drawable = drawable == null ? null : drawable.copy();
                return copy;
            } catch (CloneNotSupportedException error) {
                throw new AssertionError(error);
            }
        }
    }

    List<Layer> layers = new ArrayList<>();
    private int mode = PADDING_MODE_NEST;
    private int alpha = 255;
    private boolean isMirrored;

    LayerDrawable() {
    }

    public LayerDrawable(Drawable[] drawables) {
        for (Drawable drawable : drawables) {
            addLayer(drawable);
        }
    }

    @Override
    protected Drawable copy() {
        LayerDrawable copy = (LayerDrawable) super.copy();
        copy.layers = new ArrayList<>();
        for (Layer layer : layers) {
            copy.add(layer.copy());
        }
        return copy;
    }

    final int add(Layer layer) {
        layers.add(layer);
        if (layer.drawable != null) {
            layer.drawable.setCallback(this);
            layer.drawable.setState(getState());
        }
        return layers.size() - 1;
    }

    public int addLayer(Drawable drawable) {
        Layer layer = new Layer();
        layer.drawable = drawable;
        return add(layer);
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.paddingMode,
            android.R.attr.autoMirrored});
        mode = values.getInt(0, PADDING_MODE_NEST);
        isMirrored = values.getBoolean(1, false);
        values.recycle();
        int depth = parser.getDepth();
        while (nextInside(parser, depth)) {
            if (!parser.getName().equals("item")) {
                continue;
            }
            values = resources.obtain(theme, attributes, new int[] {android.R.attr.id, android.R.attr.left,
                android.R.attr.top, android.R.attr.right, android.R.attr.bottom, android.R.attr.start,
                android.R.attr.end, android.R.attr.width, android.R.attr.height, android.R.attr.gravity,
                android.R.attr.drawable});
            Layer layer = new Layer();
            layer.id = values.getResourceId(0, -1);
            layer.left = values.getDimensionPixelOffset(1, 0);
            layer.top = values.getDimensionPixelOffset(2, 0);
            layer.right = values.getDimensionPixelOffset(3, 0);
            layer.bottom = values.getDimensionPixelOffset(4, 0);
            layer.start = values.getDimensionPixelOffset(5, INSET_UNDEFINED);
            layer.end = values.getDimensionPixelOffset(6, INSET_UNDEFINED);
            layer.width = values.getDimensionPixelSize(7, -1);
            layer.height = values.getDimensionPixelSize(8, -1);
            layer.gravity = values.getInt(9, 0);
            layer.drawable = values.getDrawable(10);
            values.recycle();
            if (layer.drawable == null) {
                layer.drawable = inside(resources, parser, theme);
            }
            add(layer);
        }
    }

    public Drawable findDrawableByLayerId(int id) {
        int index = findIndexByLayerId(id);
        return index < 0 ? null : layers.get(index).drawable;
    }

    public int findIndexByLayerId(int id) {
        for (int i = layers.size() - 1; i >= 0; i--) {
            if (layers.get(i).id == id) {
                return i;
            }
        }
        return -1;
    }

    public boolean setDrawableByLayerId(int id, Drawable drawable) {
        int index = findIndexByLayerId(id);
        if (index < 0) {
            return false;
        }
        setDrawable(index, drawable);
        return true;
    }

    public void setDrawable(int index, Drawable drawable) {
        Layer layer = layers.get(index);
        if (layer.drawable != null) {
            layer.drawable.setCallback(null);
        }
        layer.drawable = drawable;
        if (drawable != null) {
            drawable.setCallback(this);
            drawable.setState(getState());
            drawable.setLevel(getLevel());
        }
        onBoundsChange(getBounds());
        invalidateSelf();
    }

    public int getNumberOfLayers() {
        return layers.size();
    }

    public Drawable getDrawable(int index) {
        return layers.get(index).drawable;
    }

    public void setId(int index, int id) {
        layers.get(index).id = id;
    }

    public int getId(int index) {
        return layers.get(index).id;
    }

    public void setLayerSize(int index, int width, int height) {
        layers.get(index).width = width;
        layers.get(index).height = height;
    }

    public void setLayerWidth(int index, int width) {
        layers.get(index).width = width;
    }

    public void setLayerHeight(int index, int height) {
        layers.get(index).height = height;
    }

    public void setLayerGravity(int index, int gravity) {
        layers.get(index).gravity = gravity;
    }

    public void setLayerInset(int index, int left, int top, int right, int bottom) {
        Layer layer = layers.get(index);
        layer.left = left;
        layer.top = top;
        layer.right = right;
        layer.bottom = bottom;
    }

    public void setLayerInsetTop(int index, int top) {
        layers.get(index).top = top;
    }

    public void setLayerInsetBottom(int index, int bottom) {
        layers.get(index).bottom = bottom;
    }

    public void setPaddingMode(int mode) {
        this.mode = mode;
    }

    @Override
    public void draw(Canvas canvas) {
        for (Layer layer : layers) {
            if (layer.drawable != null) {
                layer.drawable.draw(canvas);
            }
        }
    }

    private int before(Layer layer) {
        boolean isBack = getLayoutDirection() == 1;
        int side = isBack ? layer.end : layer.start;
        return side == INSET_UNDEFINED ? layer.left : side;
    }

    private int after(Layer layer) {
        boolean isBack = getLayoutDirection() == 1;
        int side = isBack ? layer.start : layer.end;
        return side == INSET_UNDEFINED ? layer.right : side;
    }

    @Override
    protected void onBoundsChange(Rect bounds) {
        Rect used = new Rect();
        Rect padding = new Rect();
        for (Layer layer : layers) {
            Drawable drawable = layer.drawable;
            if (drawable == null) {
                continue;
            }
            Rect room = new Rect(bounds.left + before(layer) + used.left, bounds.top + layer.top + used.top,
                    bounds.right - after(layer) - used.right, bounds.bottom - layer.bottom - used.bottom);
            int width = layer.width < 0 ? drawable.getIntrinsicWidth() : layer.width;
            int height = layer.height < 0 ? drawable.getIntrinsicHeight() : layer.height;
            int gravity = layer.gravity;
            if (gravity == 0) {
                gravity = (layer.width < 0 ? Gravity.FILL_HORIZONTAL : Gravity.START) | (layer.height < 0
                        ? Gravity.FILL_VERTICAL : Gravity.TOP);
            } else {
                if ((gravity & Gravity.HORIZONTAL_GRAVITY_MASK) == 0) {
                    gravity |= layer.width < 0 ? Gravity.FILL_HORIZONTAL : Gravity.START;
                }
                if ((gravity & Gravity.VERTICAL_GRAVITY_MASK) == 0) {
                    gravity |= layer.height < 0 ? Gravity.FILL_VERTICAL : Gravity.TOP;
                }
            }
            Rect place = new Rect();
            Gravity.apply(gravity, width < 0 ? room.width() : width, height < 0 ? room.height() : height, room,
                    place, getLayoutDirection());
            drawable.setBounds(place);
            if (mode == PADDING_MODE_NEST && drawable.getPadding(padding)) {
                used.set(used.left + padding.left, used.top + padding.top, used.right + padding.right, used.bottom
                        + padding.bottom);
            }
        }
    }

    @Override
    public boolean getPadding(Rect result) {
        result.set(0, 0, 0, 0);
        Rect each = new Rect();
        for (Layer layer : layers) {
            if (layer.drawable == null) {
                continue;
            }
            layer.drawable.getPadding(each);
            if (mode == PADDING_MODE_NEST) {
                result.set(result.left + each.left, result.top + each.top, result.right + each.right, result.bottom
                        + each.bottom);
            } else {
                result.set(Math.max(result.left, each.left), Math.max(result.top, each.top), Math.max(result.right,
                        each.right), Math.max(result.bottom, each.bottom));
            }
        }
        return (result.left | result.top | result.right | result.bottom) != 0;
    }

    private int size(boolean isWidth) {
        int most = -1;
        int used = 0;
        Rect padding = new Rect();
        for (Layer layer : layers) {
            if (layer.drawable == null) {
                continue;
            }
            int own = isWidth ? layer.width < 0 ? layer.drawable.getIntrinsicWidth() : layer.width : layer.height < 0
                    ? layer.drawable.getIntrinsicHeight() : layer.height;
            if (own >= 0) {
                most = Math.max(most, own + used + (isWidth ? before(layer) + after(layer) : layer.top
                        + layer.bottom));
            }
            if (mode == PADDING_MODE_NEST && layer.drawable.getPadding(padding)) {
                used += isWidth ? padding.left + padding.right : padding.top + padding.bottom;
            }
        }
        return most;
    }

    @Override
    public int getIntrinsicWidth() {
        return size(true);
    }

    @Override
    public int getIntrinsicHeight() {
        return size(false);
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
    public void setAlpha(int alpha) {
        this.alpha = alpha;
        for (Layer layer : layers) {
            if (layer.drawable != null) {
                layer.drawable.setAlpha(alpha);
            }
        }
    }

    @Override
    public int getAlpha() {
        return alpha;
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        for (Layer layer : layers) {
            if (layer.drawable != null) {
                layer.drawable.setColorFilter(filter);
            }
        }
    }

    @Override
    public void setTintList(ColorStateList colors) {
        for (Layer layer : layers) {
            if (layer.drawable != null) {
                layer.drawable.setTintList(colors);
            }
        }
    }

    @Override
    public void setTintMode(PorterDuff.Mode mode) {
        for (Layer layer : layers) {
            if (layer.drawable != null) {
                layer.drawable.setTintMode(mode);
            }
        }
    }

    @Override
    public void setAutoMirrored(boolean isOn) {
        isMirrored = isOn;
    }

    @Override
    public boolean isAutoMirrored() {
        return isMirrored;
    }

    @Override
    public void setHotspot(float x, float y) {
        for (Layer layer : layers) {
            if (layer.drawable != null) {
                layer.drawable.setHotspot(x, y);
            }
        }
    }

    @Override
    public boolean setVisible(boolean isVisible, boolean restarts) {
        for (Layer layer : layers) {
            if (layer.drawable != null) {
                layer.drawable.setVisible(isVisible, restarts);
            }
        }
        return super.setVisible(isVisible, restarts);
    }

    @Override
    public boolean isStateful() {
        for (Layer layer : layers) {
            if (layer.drawable != null && layer.drawable.isStateful()) {
                return true;
            }
        }
        return false;
    }

    @Override
    protected boolean onStateChange(int[] states) {
        boolean hasChanged = false;
        for (Layer layer : layers) {
            hasChanged |= layer.drawable != null && layer.drawable.isStateful() && layer.drawable.setState(states);
        }
        if (hasChanged) {
            onBoundsChange(getBounds());
        }
        return hasChanged;
    }

    @Override
    protected boolean onLevelChange(int level) {
        boolean hasChanged = false;
        for (Layer layer : layers) {
            hasChanged |= layer.drawable != null && layer.drawable.setLevel(level);
        }
        return hasChanged;
    }

    @Override
    public boolean onLayoutDirectionChanged(int direction) {
        for (Layer layer : layers) {
            if (layer.drawable != null) {
                layer.drawable.setLayoutDirection(direction);
            }
        }
        onBoundsChange(getBounds());
        return true;
    }

    @Override
    public void jumpToCurrentState() {
        for (Layer layer : layers) {
            if (layer.drawable != null) {
                layer.drawable.jumpToCurrentState();
            }
        }
    }

    @Override
    public int getOpacity() {
        for (Layer layer : layers) {
            if (layer.drawable != null && layer.drawable.getOpacity() == PixelFormat.OPAQUE
                    && layer.drawable.getBounds().equals(getBounds())) {
                return PixelFormat.OPAQUE;
            }
        }
        return PixelFormat.TRANSLUCENT;
    }

    @Override
    public void getOutline(Outline outline) {
        for (Layer layer : layers) {
            if (layer.drawable != null) {
                layer.drawable.getOutline(outline);
                if (!outline.isEmpty()) {
                    return;
                }
            }
        }
    }
}

package android.graphics.drawable;

import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Outline;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.util.AttributeSet;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** The icon of an app. Its two layers are bigger than what one sees of them. */
public class AdaptiveIconDrawable extends Drawable implements Drawable.Callback {
    private Drawable background;
    private Drawable foreground;
    private Drawable single;
    private int alpha = 255;

    AdaptiveIconDrawable() {
    }

    public AdaptiveIconDrawable(Drawable background, Drawable foreground) {
        this(background, foreground, null);
    }

    public AdaptiveIconDrawable(Drawable background, Drawable foreground, Drawable single) {
        this.background = background;
        this.foreground = foreground;
        this.single = single;
        listen();
    }

    private void listen() {
        for (Drawable layer : new Drawable[] {background, foreground, single}) {
            if (layer != null) {
                layer.setCallback(this);
            }
        }
    }

    @Override
    protected Drawable copy() {
        return new AdaptiveIconDrawable(background == null ? null : background.copy(), foreground == null ? null
                : foreground.copy(), single == null ? null : single.copy());
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        int depth = parser.getDepth();
        while (nextInside(parser, depth)) {
            String name = parser.getName();
            TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.drawable});
            Drawable layer = values.getDrawable(0);
            values.recycle();
            layer = layer == null ? inside(resources, parser, theme) : layer;
            if (name.equals("background")) {
                background = layer;
            } else if (name.equals("foreground")) {
                foreground = layer;
            } else if (name.equals("monochrome")) {
                single = layer;
            }
        }
        listen();
    }

    public static float getExtraInsetFraction() {
        return 0.25f;
    }

    public Drawable getBackground() {
        return background;
    }

    public Drawable getForeground() {
        return foreground;
    }

    public Drawable getMonochrome() {
        return single;
    }

    public Path getIconMask() {
        Outline outline = new Outline();
        getOutline(outline);
        return outline.toPath();
    }

    @Override
    protected void onBoundsChange(Rect bounds) {
        int moreX = bounds.width() / 4;
        int moreY = bounds.height() / 4;
        for (Drawable layer : new Drawable[] {background, foreground}) {
            if (layer != null) {
                layer.setBounds(bounds.left - moreX, bounds.top - moreY, bounds.right + moreX, bounds.bottom
                        + moreY);
            }
        }
    }

    @Override
    public void draw(Canvas canvas) {
        canvas.save();
        canvas.clipPath(getIconMask());
        if (background != null) {
            background.draw(canvas);
        }
        if (foreground != null) {
            foreground.draw(canvas);
        }
        canvas.restore();
    }

    @Override
    public void getOutline(Outline outline) {
        outline.setRoundRect(getBounds(), getBounds().width() * 0.28f);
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
    public int getIntrinsicWidth() {
        int size = Math.max(background == null ? -1 : background.getIntrinsicWidth(), foreground == null ? -1
                : foreground.getIntrinsicWidth());
        return size < 0 ? -1 : (int) (size / 1.5f);
    }

    @Override
    public int getIntrinsicHeight() {
        int size = Math.max(background == null ? -1 : background.getIntrinsicHeight(), foreground == null ? -1
                : foreground.getIntrinsicHeight());
        return size < 0 ? -1 : (int) (size / 1.5f);
    }

    @Override
    public void setAlpha(int alpha) {
        this.alpha = alpha;
        for (Drawable layer : new Drawable[] {background, foreground}) {
            if (layer != null) {
                layer.setAlpha(alpha);
            }
        }
    }

    @Override
    public int getAlpha() {
        return alpha;
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        for (Drawable layer : new Drawable[] {background, foreground}) {
            if (layer != null) {
                layer.setColorFilter(filter);
            }
        }
    }

    @Override
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}

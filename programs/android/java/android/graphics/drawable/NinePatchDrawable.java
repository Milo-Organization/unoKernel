package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.NinePatch;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.graphics.Rect;
import android.util.AttributeSet;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

public class NinePatchDrawable extends Drawable {
    private NinePatch patch;
    private Rect padding = new Rect();
    private Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);
    private ColorFilter filter;
    private ColorStateList tint;
    private PorterDuff.Mode tintMode;

    NinePatchDrawable() {
    }

    public NinePatchDrawable(Bitmap bitmap, byte[] chunk, Rect padding, String name) {
        this(null, bitmap, chunk, padding, name);
    }

    public NinePatchDrawable(Resources resources, Bitmap bitmap, byte[] chunk, Rect padding, String name) {
        this(new NinePatch(bitmap, chunk, name));
        if (padding != null) {
            this.padding.set(padding);
        }
    }

    public NinePatchDrawable(NinePatch patch) {
        this.patch = patch;
        padding.set(patch.getPadding());
    }

    public NinePatchDrawable(Resources resources, NinePatch patch) {
        this(patch);
    }

    /** One of a file whose picture is for another density than the screen's. */
    public NinePatchDrawable(Bitmap bitmap, byte[] chunk, float scale) {
        this(new NinePatch(bitmap, chunk, scale));
    }

    @Override
    protected Drawable copy() {
        NinePatchDrawable copy = (NinePatchDrawable) super.copy();
        copy.paint = new Paint(paint);
        return copy;
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.src,
            android.R.attr.tint, android.R.attr.tintMode, android.R.attr.alpha});
        Drawable source = values.getDrawable(0);
        if (source instanceof NinePatchDrawable) {
            patch = ((NinePatchDrawable) source).patch;
            padding = ((NinePatchDrawable) source).padding;
        }
        tint = values.getColorStateList(1);
        tintMode = tintMode(values.getInt(2, -1));
        paint.setAlpha(Math.round(values.getFloat(3, 1) * 255));
        values.recycle();
    }

    @Override
    public void draw(Canvas canvas) {
        if (patch != null) {
            paint.setColorFilter(filter == null ? tint(tint, tintMode, getState()) : filter);
            patch.draw(canvas, getBounds(), paint);
        }
    }

    public Paint getPaint() {
        return paint;
    }

    @Override
    public boolean getPadding(Rect result) {
        result.set(padding);
        return (padding.left | padding.top | padding.right | padding.bottom) != 0;
    }

    @Override
    public void setAlpha(int alpha) {
        paint.setAlpha(alpha);
        invalidateSelf();
    }

    @Override
    public int getAlpha() {
        return paint.getAlpha();
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        this.filter = filter;
        invalidateSelf();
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
    public boolean isStateful() {
        return tint != null && tint.isStateful();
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
        return patch == null ? -1 : patch.getWidth();
    }

    @Override
    public int getIntrinsicHeight() {
        return patch == null ? -1 : patch.getHeight();
    }

    @Override
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}

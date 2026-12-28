package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.util.AttributeSet;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

public class ColorDrawable extends Drawable {
    private int color;
    private int alpha = 255;
    private ColorFilter filter;
    private ColorStateList tint;
    private PorterDuff.Mode tintMode;

    public ColorDrawable() {
    }

    public ColorDrawable(int color) {
        this.color = color;
    }

    public int getColor() {
        return mixed();
    }

    public void setColor(int color) {
        this.color = color;
        alpha = 255;
        invalidateSelf();
    }

    private int mixed() {
        return color & 0xFFFFFF | (color >>> 24) * (alpha + (alpha >> 7)) >> 8 << 24;
    }

    @Override
    public void draw(Canvas canvas) {
        int shown = mixed();
        ColorFilter used = filter == null ? tint(tint, tintMode, getState()) : filter;
        if (shown >>> 24 != 0 || used != null) {
            Paint paint = new Paint();
            paint.setColor(shown);
            paint.setColorFilter(used);
            canvas.drawRect(getBounds(), paint);
        }
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.color});
        color = values.getColor(0, 0);
        values.recycle();
    }

    @Override
    public void setAlpha(int alpha) {
        this.alpha = alpha;
        invalidateSelf();
    }

    @Override
    public int getAlpha() {
        return mixed() >>> 24;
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
    public int getOpacity() {
        int shown = mixed() >>> 24;
        return shown == 255 ? PixelFormat.OPAQUE : shown == 0 ? PixelFormat.TRANSPARENT : PixelFormat.TRANSLUCENT;
    }

    @Override
    public void getOutline(Outline outline) {
        outline.setRect(getBounds());
        outline.setAlpha(getAlpha() / 255f);
    }
}

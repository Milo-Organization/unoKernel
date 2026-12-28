package android.graphics.drawable;

import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.util.AttributeSet;
import android.util.TypedValue;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

public class InsetDrawable extends DrawableWrapper {
    /** Left, top, right and bottom, first in pixels and then as parts of the size. */
    private final int[] sizes = new int[4];
    private final float[] parts = new float[4];

    InsetDrawable() {
        super(null);
    }

    public InsetDrawable(Drawable drawable, int inset) {
        this(drawable, inset, inset, inset, inset);
    }

    public InsetDrawable(Drawable drawable, float part) {
        this(drawable, part, part, part, part);
    }

    public InsetDrawable(Drawable drawable, int left, int top, int right, int bottom) {
        super(drawable);
        sizes[0] = left;
        sizes[1] = top;
        sizes[2] = right;
        sizes[3] = bottom;
    }

    public InsetDrawable(Drawable drawable, float left, float top, float right, float bottom) {
        super(drawable);
        parts[0] = left;
        parts[1] = top;
        parts[2] = right;
        parts[3] = bottom;
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.insetLeft,
            android.R.attr.insetTop, android.R.attr.insetRight, android.R.attr.insetBottom, android.R.attr.inset});
        for (int i = 0; i < 4; i++) {
            int from = values.hasValue(i) ? i : 4;
            if (values.getType(from) == TypedValue.TYPE_FRACTION) {
                parts[i] = values.getFraction(from, 1, 1, 0);
            } else {
                sizes[i] = values.getDimensionPixelOffset(from, 0);
            }
        }
        values.recycle();
        read(resources, parser, attributes, theme);
    }

    @Override
    protected void onBoundsChange(Rect bounds) {
        // The fields don't exist yet while the class above is being made.
        if (sizes == null || getDrawable() == null) {
            return;
        }
        int width = bounds.width();
        int height = bounds.height();
        getDrawable().setBounds(bounds.left + sizes[0] + (int) (parts[0] * width), bounds.top + sizes[1]
                + (int) (parts[1] * height), bounds.right - sizes[2] - (int) (parts[2] * width), bounds.bottom
                - sizes[3] - (int) (parts[3] * height));
    }

    @Override
    public boolean getPadding(Rect padding) {
        super.getPadding(padding);
        padding.left += sizes[0];
        padding.top += sizes[1];
        padding.right += sizes[2];
        padding.bottom += sizes[3];
        return (padding.left | padding.top | padding.right | padding.bottom) != 0;
    }

    @Override
    public int getIntrinsicWidth() {
        int width = super.getIntrinsicWidth();
        float part = parts[0] + parts[2];
        return width < 0 || part >= 1 ? -1 : (int) (width / (1 - part)) + sizes[0] + sizes[2];
    }

    @Override
    public int getIntrinsicHeight() {
        int height = super.getIntrinsicHeight();
        float part = parts[1] + parts[3];
        return height < 0 || part >= 1 ? -1 : (int) (height / (1 - part)) + sizes[1] + sizes[3];
    }

    @Override
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}

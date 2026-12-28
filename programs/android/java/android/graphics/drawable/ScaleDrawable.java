package android.graphics.drawable;

import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.util.AttributeSet;
import android.view.Gravity;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Makes a drawable as big as its level says. */
public class ScaleDrawable extends DrawableWrapper {
    private float width = -1;
    private float height = -1;
    private int gravity = Gravity.LEFT;
    private boolean keepsMinimum;

    ScaleDrawable() {
        super(null);
    }

    public ScaleDrawable(Drawable drawable, int gravity, float width, float height) {
        super(drawable);
        this.gravity = gravity;
        this.width = width;
        this.height = height;
    }

    /** The parts are texts such as "50%" in many files. */
    private static float share(TypedArray values, int index) {
        String text = values.getString(index);
        if (text != null && text.endsWith("%")) {
            return Float.parseFloat(text.substring(0, text.length() - 1)) / 100;
        }
        return values.getType(index) == android.util.TypedValue.TYPE_FRACTION ? values.getFraction(index, 1, 1, -1)
                : -1;
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.scaleWidth,
            android.R.attr.scaleHeight, android.R.attr.scaleGravity, android.R.attr.useIntrinsicSizeAsMinimum,
            android.R.attr.level});
        width = share(values, 0);
        height = share(values, 1);
        gravity = values.getInt(2, Gravity.LEFT);
        keepsMinimum = values.getBoolean(3, false);
        int level = values.getInt(4, 0);
        values.recycle();
        read(resources, parser, attributes, theme);
        setLevel(level);
    }

    @Override
    protected boolean onLevelChange(int level) {
        super.onLevelChange(level);
        onBoundsChange(getBounds());
        invalidateSelf();
        return true;
    }

    @Override
    protected void onBoundsChange(Rect bounds) {
        Drawable inner = getDrawable();
        if (inner == null) {
            return;
        }
        int level = getLevel();
        int w = bounds.width();
        int h = bounds.height();
        if (width > 0) {
            int least = keepsMinimum ? inner.getIntrinsicWidth() : 0;
            w -= (int) ((w - least) * (10000 - level) * width / 10000);
        }
        if (height > 0) {
            int least = keepsMinimum ? inner.getIntrinsicHeight() : 0;
            h -= (int) ((h - least) * (10000 - level) * height / 10000);
        }
        if (w > 0 && h > 0) {
            Rect place = new Rect();
            Gravity.apply(gravity, w, h, bounds, place, getLayoutDirection());
            inner.setBounds(place);
        }
    }

    @Override
    public void draw(Canvas canvas) {
        if (getLevel() != 0) {
            super.draw(canvas);
        }
    }

    @Override
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}

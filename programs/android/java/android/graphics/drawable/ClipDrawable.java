package android.graphics.drawable;

import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.util.AttributeSet;
import android.view.Gravity;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Shows only as much of a drawable as its level says. */
public class ClipDrawable extends DrawableWrapper {
    public static final int HORIZONTAL = 1;
    public static final int VERTICAL = 2;
    private int orientation = HORIZONTAL;
    private int gravity = Gravity.LEFT;

    ClipDrawable() {
        super(null);
    }

    public ClipDrawable(Drawable drawable, int gravity, int orientation) {
        super(drawable);
        this.gravity = gravity;
        this.orientation = orientation;
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.clipOrientation,
            android.R.attr.gravity});
        orientation = values.getInt(0, HORIZONTAL);
        gravity = values.getInt(1, Gravity.LEFT);
        values.recycle();
        read(resources, parser, attributes, theme);
    }

    @Override
    protected boolean onLevelChange(int level) {
        super.onLevelChange(level);
        invalidateSelf();
        return true;
    }

    @Override
    public void draw(Canvas canvas) {
        int level = getLevel();
        if (level == 0) {
            return;
        }
        Rect bounds = getBounds();
        int width = bounds.width();
        int height = bounds.height();
        if ((orientation & HORIZONTAL) != 0) {
            width -= width * (10000 - level) / 10000;
        }
        if ((orientation & VERTICAL) != 0) {
            height -= height * (10000 - level) / 10000;
        }
        Rect shown = new Rect();
        Gravity.apply(gravity, width, height, bounds, shown, getLayoutDirection());
        if (width > 0 && height > 0) {
            canvas.save();
            canvas.clipRect(shown);
            super.draw(canvas);
            canvas.restore();
        }
    }

    @Override
    public int getOpacity() {
        return android.graphics.PixelFormat.TRANSLUCENT;
    }
}

package android.graphics.drawable;

import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.util.AttributeSet;
import android.util.TypedValue;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Turns a drawable as far as its level says. */
public class RotateDrawable extends DrawableWrapper {
    private float from;
    private float to = 360;
    private float pivotX = 0.5f;
    private float pivotY = 0.5f;
    private boolean isPartX = true;
    private boolean isPartY = true;

    public RotateDrawable() {
        super(null);
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.fromDegrees,
            android.R.attr.toDegrees, android.R.attr.pivotX, android.R.attr.pivotY});
        from = values.getFloat(0, 0);
        to = values.getFloat(1, 360);
        if (values.hasValue(2)) {
            isPartX = values.getType(2) == TypedValue.TYPE_FRACTION;
            pivotX = isPartX ? values.getFraction(2, 1, 1, 0.5f) : values.getFloat(2, 0);
        }
        if (values.hasValue(3)) {
            isPartY = values.getType(3) == TypedValue.TYPE_FRACTION;
            pivotY = isPartY ? values.getFraction(3, 1, 1, 0.5f) : values.getFloat(3, 0);
        }
        values.recycle();
        read(resources, parser, attributes, theme);
    }

    public void setFromDegrees(float degrees) {
        from = degrees;
        invalidateSelf();
    }

    public float getFromDegrees() {
        return from;
    }

    public void setToDegrees(float degrees) {
        to = degrees;
        invalidateSelf();
    }

    public float getToDegrees() {
        return to;
    }

    public void setPivotX(float x) {
        pivotX = x;
        invalidateSelf();
    }

    public void setPivotY(float y) {
        pivotY = y;
        invalidateSelf();
    }

    public void setPivotXRelative(boolean isPart) {
        isPartX = isPart;
    }

    public void setPivotYRelative(boolean isPart) {
        isPartY = isPart;
    }

    @Override
    protected boolean onLevelChange(int level) {
        super.onLevelChange(level);
        invalidateSelf();
        return true;
    }

    @Override
    public void draw(Canvas canvas) {
        Rect bounds = getBounds();
        float x = isPartX ? bounds.width() * pivotX : pivotX;
        float y = isPartY ? bounds.height() * pivotY : pivotY;
        canvas.save();
        canvas.rotate(from + (to - from) * getLevel() / 10000, x + bounds.left, y + bounds.top);
        super.draw(canvas);
        canvas.restore();
    }
}

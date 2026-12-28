package android.text.style;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;

public abstract class DynamicDrawableSpan extends ReplacementSpan {
    public static final int ALIGN_BOTTOM = 0;
    public static final int ALIGN_BASELINE = 1;
    public static final int ALIGN_CENTER = 2;
    protected final int mVerticalAlignment;

    public DynamicDrawableSpan() {
        this(ALIGN_BOTTOM);
    }

    protected DynamicDrawableSpan(int alignment) {
        mVerticalAlignment = alignment;
    }

    public int getVerticalAlignment() {
        return mVerticalAlignment;
    }

    public abstract Drawable getDrawable();

    @Override
    public int getSize(Paint paint, CharSequence text, int start, int end, Paint.FontMetricsInt metrics) {
        Rect bounds = getDrawable().getBounds();
        if (metrics != null) {
            metrics.ascent = Math.min(metrics.ascent, -bounds.bottom);
            metrics.top = metrics.ascent;
        }
        return bounds.right;
    }

    @Override
    public void draw(Canvas canvas, CharSequence text, int start, int end, float x, int top, int y, int bottom,
            Paint paint) {
        Drawable picture = getDrawable();
        int height = picture.getBounds().bottom;
        int down = mVerticalAlignment == ALIGN_BASELINE ? y - height : mVerticalAlignment == ALIGN_CENTER
                ? (top + bottom - height) / 2 : bottom - height;
        canvas.save();
        canvas.translate(x, down);
        picture.draw(canvas);
        canvas.restore();
    }
}

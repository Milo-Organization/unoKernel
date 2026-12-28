package uno;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.drawable.Animatable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.RotateDrawable;
import android.os.SystemClock;
import android.util.AttributeSet;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** The circle that turns while something is going on. */
public final class CircleDrawable extends Drawable implements Animatable {
    /** Any drawable that turns all the time. */
    public static final class Turning extends RotateDrawable implements Animatable {
        private boolean isRunning;

        @Override
        public void draw(Canvas canvas) {
            if (isRunning) {
                setLevel((int) (SystemClock.uptimeMillis() % 1200 * 10000 / 1200));
            }
            super.draw(canvas);
        }

        @Override
        public void start() {
            isRunning = true;
            invalidateSelf();
        }

        @Override
        public void stop() {
            isRunning = false;
        }

        @Override
        public boolean isRunning() {
            return isRunning;
        }
    }

    private ColorStateList colors = ColorStateList.valueOf(0xFF808080);
    private int alpha = 255;
    private ColorFilter filter;
    private boolean isRunning;

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.color});
        ColorStateList found = values.getColorStateList(0);
        colors = found == null ? colors : found;
        values.recycle();
    }

    @Override
    public void draw(Canvas canvas) {
        Rect bounds = getBounds();
        float size = Math.min(bounds.width(), bounds.height());
        float wide = Math.max(2, size / 12);
        float radius = size / 2 - wide / 2 - size / 24;
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(wide);
        paint.setStrokeCap(Paint.Cap.ROUND);
        paint.setColor(colors.getColorForState(getState(), colors.getDefaultColor()));
        paint.setAlpha(paint.getAlpha() * alpha / 255);
        paint.setColorFilter(filter);
        // The arc grows and shrinks while everything turns.
        float time = SystemClock.uptimeMillis() % 5280 / 1320f;
        float phase = time % 1;
        float ahead = ease(Math.min(1, phase * 2));
        float behind = ease(Math.max(0, phase * 2 - 1));
        float start = 360 * (time / 4 * 2) + 270 * (int) time + 270 * behind - 90;
        float sweep = 20 + 270 * (ahead - behind);
        RectF area = new RectF(bounds.exactCenterX() - radius, bounds.exactCenterY() - radius, bounds.exactCenterX()
                + radius, bounds.exactCenterY() + radius);
        canvas.drawArc(area, start, sweep, false, paint);
        if (isRunning) {
            invalidateSelf();
        }
    }

    private static float ease(float share) {
        return share * share * (3 - 2 * share);
    }

    @Override
    public void start() {
        isRunning = true;
        invalidateSelf();
    }

    @Override
    public void stop() {
        isRunning = false;
    }

    @Override
    public boolean isRunning() {
        return isRunning;
    }

    @Override
    public void setAlpha(int alpha) {
        this.alpha = alpha;
        invalidateSelf();
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        this.filter = filter;
        invalidateSelf();
    }

    @Override
    public void setTintList(ColorStateList colors) {
        if (colors != null) {
            this.colors = colors;
            invalidateSelf();
        }
    }

    @Override
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}


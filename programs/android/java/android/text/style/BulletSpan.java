package android.text.style;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.text.Layout;

public class BulletSpan implements LeadingMarginSpan {
    public static final int STANDARD_GAP_WIDTH = 2;
    private final int gap;
    private final int color;
    private final int radius;

    public BulletSpan() {
        this(STANDARD_GAP_WIDTH);
    }

    public BulletSpan(int gap) {
        this(gap, 0, 4);
    }

    public BulletSpan(int gap, int color) {
        this(gap, color, 4);
    }

    public BulletSpan(int gap, int color, int radius) {
        this.gap = gap;
        this.color = color;
        this.radius = radius;
    }

    @Override
    public int getLeadingMargin(boolean isFirst) {
        return 2 * radius + gap;
    }

    @Override
    public void drawLeadingMargin(Canvas canvas, Paint paint, int x, int direction, int top, int base, int bottom,
            CharSequence text, int start, int end, boolean isFirst, Layout layout) {
        if (!isFirst) {
            return;
        }
        Paint dot = new Paint(Paint.ANTI_ALIAS_FLAG);
        dot.setColor(color == 0 ? paint.getColor() : color);
        canvas.drawCircle(x + direction * radius, (top + bottom) / 2f, radius, dot);
    }
}

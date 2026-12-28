package android.text.style;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.text.Layout;

public class QuoteSpan implements LeadingMarginSpan {
    private final int color;
    private final int stripe;
    private final int gap;

    public QuoteSpan() {
        this(0xFF0000FF);
    }

    public QuoteSpan(int color) {
        this(color, 2, 2);
    }

    public QuoteSpan(int color, int stripe, int gap) {
        this.color = color;
        this.stripe = stripe;
        this.gap = gap;
    }

    public int getColor() {
        return color;
    }

    @Override
    public int getLeadingMargin(boolean isFirst) {
        return stripe + gap;
    }

    @Override
    public void drawLeadingMargin(Canvas canvas, Paint paint, int x, int direction, int top, int base, int bottom,
            CharSequence text, int start, int end, boolean isFirst, Layout layout) {
        Paint line = new Paint();
        line.setColor(color);
        canvas.drawRect(Math.min(x, x + direction * stripe), top, Math.max(x, x + direction * stripe), bottom, line);
    }
}

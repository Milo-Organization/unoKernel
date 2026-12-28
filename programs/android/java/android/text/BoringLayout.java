package android.text;

import android.graphics.Paint;

/** Text in a single line. */
public class BoringLayout extends Layout {
    public static class Metrics extends Paint.FontMetricsInt {
        public int width;
    }

    public BoringLayout(CharSequence text, TextPaint paint, int width, Alignment alignment, float multiplier,
            float add, Metrics metrics, boolean withPadding) {
        super(text, paint, width, alignment, multiplier, add);
    }

    public BoringLayout(CharSequence text, TextPaint paint, int width, Alignment alignment, float multiplier,
            float add, Metrics metrics, boolean withPadding, TextUtils.TruncateAt ellipsize, int ellipsizedWidth) {
        super(text, paint, width, alignment, multiplier, add, ellipsize, ellipsizedWidth, 1, null);
    }

    public static Metrics isBoring(CharSequence text, TextPaint paint) {
        return isBoring(text, paint, null);
    }

    public static Metrics isBoring(CharSequence text, TextPaint paint, Metrics metrics) {
        if (text instanceof Spanned || text.toString().indexOf('\n') >= 0) {
            return null;
        }
        Metrics result = metrics == null ? new Metrics() : metrics;
        paint.getFontMetricsInt(result);
        result.width = (int) Math.ceil(paint.measureText(text, 0, text.length()));
        return result;
    }
}

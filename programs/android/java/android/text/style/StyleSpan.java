package android.text.style;

import android.graphics.Typeface;
import android.text.TextPaint;

public class StyleSpan extends MetricAffectingSpan {
    private final int style;

    public StyleSpan(int style) {
        this.style = style;
    }

    public int getStyle() {
        return style;
    }

    @Override
    public void updateDrawState(TextPaint paint) {
        updateMeasureState(paint);
    }

    @Override
    public void updateMeasureState(TextPaint paint) {
        Typeface old = paint.getTypeface();
        paint.setTypeface(Typeface.create(old, (old == null ? 0 : old.getStyle()) | style));
    }
}

package android.text.style;

import android.text.TextPaint;

public class SuperscriptSpan extends MetricAffectingSpan {
    @Override
    public void updateDrawState(TextPaint paint) {
        updateMeasureState(paint);
    }

    @Override
    public void updateMeasureState(TextPaint paint) {
        paint.baselineShift += (int) (paint.ascent() / 2);
    }
}

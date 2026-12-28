package android.text.style;

import android.text.TextPaint;

public class ScaleXSpan extends MetricAffectingSpan {
    private final float share;

    public ScaleXSpan(float share) {
        this.share = share;
    }

    @Override
    public void updateDrawState(TextPaint paint) {
        updateMeasureState(paint);
    }

    @Override
    public void updateMeasureState(TextPaint paint) {
        paint.setTextScaleX(paint.getTextScaleX() * share);
    }
}

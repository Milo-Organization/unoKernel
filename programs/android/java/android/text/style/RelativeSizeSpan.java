package android.text.style;

import android.text.TextPaint;

public class RelativeSizeSpan extends MetricAffectingSpan {
    private final float share;

    public RelativeSizeSpan(float share) {
        this.share = share;
    }

    public float getSizeChange() {
        return share;
    }

    @Override
    public void updateDrawState(TextPaint paint) {
        updateMeasureState(paint);
    }

    @Override
    public void updateMeasureState(TextPaint paint) {
        paint.setTextSize(paint.getTextSize() * share);
    }
}

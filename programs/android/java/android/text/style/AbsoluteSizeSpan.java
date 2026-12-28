package android.text.style;

import android.text.TextPaint;

public class AbsoluteSizeSpan extends MetricAffectingSpan {
    private final int size;
    private final boolean isDip;

    public AbsoluteSizeSpan(int size) {
        this(size, false);
    }

    public AbsoluteSizeSpan(int size, boolean isDip) {
        this.size = size;
        this.isDip = isDip;
    }

    public int getSize() {
        return size;
    }

    public boolean getDip() {
        return isDip;
    }

    @Override
    public void updateDrawState(TextPaint paint) {
        updateMeasureState(paint);
    }

    @Override
    public void updateMeasureState(TextPaint paint) {
        paint.setTextSize(isDip ? size * paint.density : size);
    }
}

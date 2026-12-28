package android.text.style;

import android.graphics.Typeface;
import android.text.TextPaint;

public class TypefaceSpan extends MetricAffectingSpan {
    private final String family;
    private final Typeface typeface;

    public TypefaceSpan(String family) {
        this.family = family;
        typeface = Typeface.create(family, 0);
    }

    public TypefaceSpan(Typeface typeface) {
        family = null;
        this.typeface = typeface;
    }

    public String getFamily() {
        return family;
    }

    public Typeface getTypeface() {
        return family == null ? typeface : null;
    }

    @Override
    public void updateDrawState(TextPaint paint) {
        updateMeasureState(paint);
    }

    @Override
    public void updateMeasureState(TextPaint paint) {
        Typeface old = paint.getTypeface();
        paint.setTypeface(old == null || old.getStyle() == 0 ? typeface : Typeface.create(typeface, old.getStyle()));
    }
}

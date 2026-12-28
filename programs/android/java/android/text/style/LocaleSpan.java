package android.text.style;

import android.text.TextPaint;

public class LocaleSpan extends MetricAffectingSpan {
    private final java.util.Locale locale;

    public LocaleSpan(java.util.Locale locale) {
        this.locale = locale;
    }

    public java.util.Locale getLocale() {
        return locale;
    }

    @Override
    public void updateDrawState(TextPaint paint) {
    }

    @Override
    public void updateMeasureState(TextPaint paint) {
    }
}

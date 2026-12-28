package android.text.style;

import android.text.TextPaint;

public abstract class CharacterStyle {
    public abstract void updateDrawState(TextPaint paint);

    /** The same again, because one mark can only be on a text once. */
    public static CharacterStyle wrap(CharacterStyle style) {
        if (style instanceof MetricAffectingSpan) {
            return new MetricAffectingSpan() {
                @Override
                public void updateDrawState(TextPaint paint) {
                    style.updateDrawState(paint);
                }

                @Override
                public void updateMeasureState(TextPaint paint) {
                    ((MetricAffectingSpan) style).updateMeasureState(paint);
                }
            };
        }
        return new CharacterStyle() {
            @Override
            public void updateDrawState(TextPaint paint) {
                style.updateDrawState(paint);
            }
        };
    }

    public CharacterStyle getUnderlying() {
        return this;
    }
}

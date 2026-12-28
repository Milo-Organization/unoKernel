package android.text.style;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.TypedArray;
import android.graphics.Typeface;
import android.text.TextPaint;

public class TextAppearanceSpan extends MetricAffectingSpan {
    private static final int[] ATTRIBUTES = {android.R.attr.textSize, android.R.attr.textStyle,
        android.R.attr.textColor, android.R.attr.fontFamily};
    private final int size;
    private final int style;
    private final ColorStateList color;
    private final String family;

    public TextAppearanceSpan(Context context, int appearance) {
        this(context, appearance, -1);
    }

    public TextAppearanceSpan(Context context, int appearance, int colors) {
        TypedArray values = context.obtainStyledAttributes(appearance, ATTRIBUTES);
        size = values.getDimensionPixelSize(0, 0);
        style = values.getInt(1, 0);
        color = values.getColorStateList(2);
        family = values.getString(3);
        values.recycle();
    }

    public TextAppearanceSpan(String family, int style, int size, ColorStateList color, ColorStateList link) {
        this.family = family;
        this.style = style;
        this.size = size;
        this.color = color;
    }

    public int getTextSize() {
        return size;
    }

    public ColorStateList getTextColor() {
        return color;
    }

    public int getTextStyle() {
        return style;
    }

    public String getFamily() {
        return family;
    }

    @Override
    public void updateDrawState(TextPaint paint) {
        updateMeasureState(paint);
        if (color != null) {
            paint.setColor(color.getColorForState(paint.drawableState, color.getDefaultColor()));
        }
    }

    @Override
    public void updateMeasureState(TextPaint paint) {
        if (size > 0) {
            paint.setTextSize(size);
        }
        if (family != null || style != 0) {
            Typeface base = family == null ? paint.getTypeface() : Typeface.create(family, 0);
            paint.setTypeface(Typeface.create(base, (base == null ? 0 : base.getStyle()) | style));
        }
    }
}

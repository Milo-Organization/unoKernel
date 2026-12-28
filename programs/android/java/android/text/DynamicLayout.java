package android.text;

public class DynamicLayout extends Layout {
    public DynamicLayout(CharSequence text, TextPaint paint, int width, Alignment alignment, float multiplier,
            float add, boolean withPadding) {
        super(text, paint, width, alignment, multiplier, add);
    }
}

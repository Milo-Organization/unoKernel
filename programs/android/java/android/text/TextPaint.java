package android.text;

import android.graphics.Paint;

public class TextPaint extends Paint {
    public int bgColor;
    public int baselineShift;
    public int linkColor;
    public int[] drawableState;
    public float density = 1;

    public TextPaint() {
    }

    public TextPaint(int flags) {
        super(flags);
    }

    public TextPaint(Paint other) {
        super(other);
    }

    public void set(TextPaint other) {
        super.set(other);
        bgColor = other.bgColor;
        baselineShift = other.baselineShift;
        linkColor = other.linkColor;
        drawableState = other.drawableState;
        density = other.density;
    }
}

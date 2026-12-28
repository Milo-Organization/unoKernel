package android.text.style;

import android.graphics.Canvas;
import android.graphics.Paint;

public interface LineBackgroundSpan extends ParagraphStyle {
    void drawBackground(Canvas canvas, Paint paint, int left, int right, int top, int base, int bottom,
            CharSequence text, int start, int end, int line);
}

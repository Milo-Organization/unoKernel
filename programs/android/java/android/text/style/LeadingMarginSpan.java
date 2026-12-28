package android.text.style;

import android.graphics.Canvas;
import android.graphics.Paint;
import android.text.Layout;

public interface LeadingMarginSpan extends ParagraphStyle {
    int getLeadingMargin(boolean isFirst);

    void drawLeadingMargin(Canvas canvas, Paint paint, int x, int direction, int top, int base, int bottom,
            CharSequence text, int start, int end, boolean isFirst, Layout layout);

    class Standard implements LeadingMarginSpan {
        private final int first;
        private final int rest;

        public Standard(int first, int rest) {
            this.first = first;
            this.rest = rest;
        }

        public Standard(int every) {
            this(every, every);
        }

        @Override
        public int getLeadingMargin(boolean isFirst) {
            return isFirst ? first : rest;
        }

        @Override
        public void drawLeadingMargin(Canvas canvas, Paint paint, int x, int direction, int top, int base, int bottom,
                CharSequence text, int start, int end, boolean isFirst, Layout layout) {
        }
    }
}
